use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[cfg(test)]
mod tests;

use codeint_config::PluginLimits;
use wasmtime::{Engine, ResourceLimiter, Store, StoreLimits, StoreLimitsBuilder, Trap};

use crate::PluginHostError;

const EPOCH_TICK_MS: u64 = 10;
const LIFTED_BYTES_PER_ELEMENT: usize = 32;

struct LeasedEngine {
    engine: Engine,
    leases: usize,
}

struct SharedTickerState {
    engines: Vec<LeasedEngine>,
    stop: Option<Arc<(Mutex<bool>, Condvar)>>,
    handle: Option<JoinHandle<()>>,
}

impl SharedTickerState {
    fn active_leases(&self) -> usize {
        self.engines.iter().map(|leased| leased.leases).sum()
    }
}

static SHARED_TICKER: Mutex<SharedTickerState> = Mutex::new(SharedTickerState {
    engines: Vec::new(),
    stop: None,
    handle: None,
});

fn shared_ticker() -> std::sync::MutexGuard<'static, SharedTickerState> {
    SHARED_TICKER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn tick_every_leased_engine() {
    for leased in &shared_ticker().engines {
        leased.engine.increment_epoch();
    }
}

fn spawn_ticker(stop: Arc<(Mutex<bool>, Condvar)>) -> JoinHandle<()> {
    thread::spawn(move || {
        let (lock, cvar) = &*stop;
        let mut stopped = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while !*stopped {
            let (guard, _) = cvar
                .wait_timeout(stopped, Duration::from_millis(EPOCH_TICK_MS))
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            stopped = guard;
            if !*stopped {
                drop(stopped);
                tick_every_leased_engine();
                stopped = lock
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        }
    })
}

pub(crate) struct EpochTicker {
    engine: Engine,
}

impl EpochTicker {
    pub(crate) fn acquire(engine: &Engine) -> EpochTicker {
        let mut state = shared_ticker();
        match state
            .engines
            .iter_mut()
            .find(|leased| Engine::same(&leased.engine, engine))
        {
            Some(leased) => leased.leases += 1,
            None => state.engines.push(LeasedEngine {
                engine: engine.clone(),
                leases: 1,
            }),
        }
        if state.handle.is_none() {
            let stop = Arc::new((Mutex::new(false), Condvar::new()));
            state.handle = Some(spawn_ticker(Arc::clone(&stop)));
            state.stop = Some(stop);
        }
        EpochTicker {
            engine: engine.clone(),
        }
    }

    #[cfg(test)]
    pub(crate) fn snapshot_for_test() -> (usize, bool) {
        let state = shared_ticker();
        (state.active_leases(), state.handle.is_some())
    }
}

impl Drop for EpochTicker {
    fn drop(&mut self) {
        let mut state = shared_ticker();
        if let Some(leased) = state
            .engines
            .iter_mut()
            .find(|leased| Engine::same(&leased.engine, &self.engine))
        {
            leased.leases = leased.leases.saturating_sub(1);
        }
        state.engines.retain(|leased| leased.leases > 0);
        if state.active_leases() > 0 {
            return;
        }
        let stop = state.stop.take();
        let handle = state.handle.take();
        drop(state);
        if let Some(stop) = stop {
            let (lock, cvar) = &*stop;
            let mut stopped = lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *stopped = true;
            cvar.notify_all();
        }
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

pub(crate) struct PluginStoreState {
    limits: StoreLimits,
    max_memory_bytes: usize,
    memory_limit_hit: bool,
    current_memory_bytes: usize,
    last_memory_delta: usize,
    peak_memory_bytes: usize,
}

impl PluginStoreState {
    pub(crate) fn new(limits: PluginLimits) -> PluginStoreState {
        let max_memory_bytes = limits.memory_bytes();
        PluginStoreState {
            limits: StoreLimitsBuilder::new()
                .memory_size(max_memory_bytes)
                .trap_on_grow_failure(true)
                .build(),
            max_memory_bytes,
            memory_limit_hit: false,
            current_memory_bytes: 0,
            last_memory_delta: 0,
            peak_memory_bytes: 0,
        }
    }

    pub(crate) fn reset_call_state(&mut self) {
        self.memory_limit_hit = false;
    }

    pub(crate) fn memory_limit_hit(&self) -> bool {
        self.memory_limit_hit
    }

    pub(crate) fn peak_memory_bytes(&self) -> usize {
        self.peak_memory_bytes
    }
}

impl ResourceLimiter for PluginStoreState {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.last_memory_delta = 0;
        let delta = desired.saturating_sub(current);
        let next_total = self.current_memory_bytes.checked_add(delta);
        if next_total.is_none_or(|total| total > self.max_memory_bytes) {
            self.memory_limit_hit = true;
            return Err(wasmtime::format_err!(
                "forcing trap when growing combined linear memory by {delta} bytes beyond {} bytes",
                self.max_memory_bytes
            ));
        }
        let allowed = self.limits.memory_growing(current, desired, maximum)?;
        if allowed && let Some(total) = next_total {
            self.current_memory_bytes = total;
            self.last_memory_delta = delta;
            self.peak_memory_bytes = self.peak_memory_bytes.max(total);
        }
        Ok(allowed)
    }

    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        let delta = std::mem::take(&mut self.last_memory_delta);
        self.current_memory_bytes = self.current_memory_bytes.saturating_sub(delta);
        self.limits.memory_grow_failed(error)
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.limits.table_growing(current, desired, maximum)
    }

    fn table_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.limits.table_grow_failed(error)
    }

    fn instances(&self) -> usize {
        self.limits.instances()
    }

    fn tables(&self) -> usize {
        self.limits.tables()
    }

    fn memories(&self) -> usize {
        self.limits.memories()
    }
}

pub(crate) enum LimitTrap {
    Memory,
    Time,
    Other,
}

pub(crate) fn new_limited_store(engine: &Engine, limits: PluginLimits) -> Store<PluginStoreState> {
    let mut store = Store::new(engine, PluginStoreState::new(limits));
    store.limiter(|state| state);
    store.set_hostcall_fuel(limits.memory_bytes());
    store.epoch_deadline_trap();
    arm_call_deadline(&mut store, limits);
    store
}

pub(crate) fn arm_call_deadline(store: &mut Store<PluginStoreState>, limits: PluginLimits) {
    store.data_mut().reset_call_state();
    let ticks = limits.timeout_ms.div_ceil(EPOCH_TICK_MS).saturating_add(1);
    store.set_epoch_deadline(ticks);
}

pub(crate) fn classify_trap(store: &Store<PluginStoreState>, error: &wasmtime::Error) -> LimitTrap {
    if store.data().memory_limit_hit()
        || error.downcast_ref::<Trap>() == Some(&Trap::HostcallFuelExhausted)
    {
        LimitTrap::Memory
    } else if error.downcast_ref::<Trap>() == Some(&Trap::Interrupt) {
        LimitTrap::Time
    } else {
        LimitTrap::Other
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LiftedBudget {
    pub(crate) elements: usize,
    pub(crate) bytes: usize,
}

impl LiftedBudget {
    pub(crate) fn new(elements: usize, bytes: usize) -> LiftedBudget {
        LiftedBudget { elements, bytes }
    }

    pub(crate) fn saturating_add(self, other: LiftedBudget) -> LiftedBudget {
        LiftedBudget {
            elements: self.elements.saturating_add(other.elements),
            bytes: self.bytes.saturating_add(other.bytes),
        }
    }
}

pub(crate) trait LiftedSize {
    fn lifted_budget(&self) -> LiftedBudget;
}

pub(crate) fn slice_budget<T>(items: &[T], extra_bytes: fn(&T) -> usize) -> LiftedBudget {
    let base = items.len().saturating_mul(size_of::<T>());
    let bytes = items
        .iter()
        .fold(base, |acc, item| acc.saturating_add(extra_bytes(item)));
    LiftedBudget::new(items.len(), bytes)
}

impl LiftedSize for String {
    fn lifted_budget(&self) -> LiftedBudget {
        LiftedBudget::new(1, self.len())
    }
}

impl LiftedSize for Vec<String> {
    fn lifted_budget(&self) -> LiftedBudget {
        slice_budget(self, String::len)
    }
}

pub(crate) fn enforce_lifted_budget(
    name: &str,
    limits: PluginLimits,
    budget: LiftedBudget,
) -> Result<(), PluginHostError> {
    let max_bytes = limits.memory_bytes();
    let max_elements = (max_bytes / LIFTED_BYTES_PER_ELEMENT).max(1);
    if budget.elements > max_elements || budget.bytes > max_bytes {
        return Err(PluginHostError::MemoryLimitExceeded {
            name: name.to_owned(),
            memory_mb: limits.memory_mb,
        });
    }
    Ok(())
}
