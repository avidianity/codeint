use codeint_config::PluginLimits;
use wasmtime::{Config, Engine, Instance, Module};

use super::{
    EpochTicker, LiftedBudget, LimitTrap, classify_trap, enforce_lifted_budget, new_limited_store,
};
use crate::PluginHostError;

const WASM_PAGE_BYTES: usize = 65_536;

fn encode_u32_leb128(mut value: u32, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn wasm_module_with_memories(initial_pages: &[u32]) -> Vec<u8> {
    let mut bytes = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];

    let mut memory_section = Vec::new();
    encode_u32_leb128(initial_pages.len() as u32, &mut memory_section);
    for &pages in initial_pages {
        memory_section.push(0x00);
        encode_u32_leb128(pages, &mut memory_section);
    }
    bytes.push(0x05);
    encode_u32_leb128(memory_section.len() as u32, &mut bytes);
    bytes.extend_from_slice(&memory_section);

    let mut export_section = Vec::new();
    encode_u32_leb128(initial_pages.len() as u32, &mut export_section);
    for index in 0..initial_pages.len() {
        let name = format!("m{index}");
        encode_u32_leb128(name.len() as u32, &mut export_section);
        export_section.extend_from_slice(name.as_bytes());
        export_section.push(0x02);
        encode_u32_leb128(index as u32, &mut export_section);
    }
    bytes.push(0x07);
    encode_u32_leb128(export_section.len() as u32, &mut bytes);
    bytes.extend_from_slice(&export_section);

    bytes
}

fn multi_memory_engine() -> Engine {
    let mut config = Config::new();
    config.epoch_interruption(true);
    config.wasm_multi_memory(true);
    Engine::new(&config).expect("engine with multi-memory and epoch interruption")
}

#[test]
fn enforce_lifted_budget_rejects_excessive_bytes_and_elements() {
    let limits = PluginLimits {
        memory_mb: 1,
        timeout_ms: 1_000,
    };
    let max_bytes = limits.memory_bytes();
    let max_elements = max_bytes / 32;

    assert!(
        enforce_lifted_budget("probe", limits, LiftedBudget::new(max_elements, max_bytes)).is_ok()
    );
    assert!(matches!(
        enforce_lifted_budget("probe", limits, LiftedBudget::new(1, max_bytes + 1)),
        Err(PluginHostError::MemoryLimitExceeded { ref name, memory_mb: 1 }) if name == "probe"
    ));
    assert!(matches!(
        enforce_lifted_budget("probe", limits, LiftedBudget::new(max_elements + 1, 0)),
        Err(PluginHostError::MemoryLimitExceeded { ref name, memory_mb: 1 }) if name == "probe"
    ));
}

#[test]
fn shared_epoch_ticker_reference_counts_leases_and_stops_cleanly() {
    let mut config = Config::new();
    config.epoch_interruption(true);
    let engine = Engine::new(&config).expect("engine with epoch interruption");

    assert_eq!(EpochTicker::snapshot_for_test(), (0, false));
    let first = EpochTicker::acquire(&engine);
    assert_eq!(EpochTicker::snapshot_for_test(), (1, true));
    let second = EpochTicker::acquire(&engine);
    assert_eq!(EpochTicker::snapshot_for_test(), (2, true));
    drop(first);
    assert_eq!(EpochTicker::snapshot_for_test(), (1, true));
    drop(second);
    assert_eq!(EpochTicker::snapshot_for_test(), (0, false));
}

#[test]
fn single_memory_plugin_enforces_limit_and_tracks_peak() {
    let engine = multi_memory_engine();
    let limits = PluginLimits {
        memory_mb: 1,
        timeout_ms: 1_000,
    };
    let module = Module::new(&engine, wasm_module_with_memories(&[8])).expect("compile module");
    let mut store = new_limited_store(&engine, limits);
    let instance = Instance::new(&mut store, &module, &[]).expect("instantiate 8-page module");
    assert_eq!(store.data().peak_memory_bytes(), 8 * WASM_PAGE_BYTES);

    let memory = instance.get_memory(&mut store, "m0").expect("export m0");
    memory
        .grow(&mut store, 8)
        .expect("grow to exact 1 MiB limit");
    assert_eq!(store.data().peak_memory_bytes(), 16 * WASM_PAGE_BYTES);

    let err = memory
        .grow(&mut store, 1)
        .expect_err("growing past 1 MiB must fail");
    assert!(matches!(classify_trap(&store, &err), LimitTrap::Memory));
    assert_eq!(store.data().peak_memory_bytes(), 16 * WASM_PAGE_BYTES);
}

#[test]
fn multi_memory_plugin_enforces_combined_limit_and_tracks_combined_peak() {
    let engine = multi_memory_engine();
    let limits = PluginLimits {
        memory_mb: 1,
        timeout_ms: 1_000,
    };

    let fit_module =
        Module::new(&engine, wasm_module_with_memories(&[8, 8])).expect("compile [8, 8]");
    let mut store = new_limited_store(&engine, limits);
    let instance = Instance::new(&mut store, &fit_module, &[]).expect("instantiate [8, 8]");
    assert_eq!(
        store.data().peak_memory_bytes(),
        16 * WASM_PAGE_BYTES,
        "peak memory must reflect combined linear memory across both memories"
    );

    let second = instance.get_memory(&mut store, "m1").expect("export m1");
    let grow_err = second
        .grow(&mut store, 1)
        .expect_err("combined growth to 17 pages must exceed 1 MiB limit");
    assert!(matches!(
        classify_trap(&store, &grow_err),
        LimitTrap::Memory
    ));
    assert_eq!(store.data().peak_memory_bytes(), 16 * WASM_PAGE_BYTES);

    let over_module =
        Module::new(&engine, wasm_module_with_memories(&[10, 10])).expect("compile [10, 10]");
    let mut over_store = new_limited_store(&engine, limits);
    let init_err = Instance::new(&mut over_store, &over_module, &[])
        .expect_err("two 10-page memories (1280 KiB combined) must exceed 1 MiB limit");
    assert!(matches!(
        classify_trap(&over_store, &init_err),
        LimitTrap::Memory
    ));
    assert_eq!(over_store.data().peak_memory_bytes(), 10 * WASM_PAGE_BYTES);
}
