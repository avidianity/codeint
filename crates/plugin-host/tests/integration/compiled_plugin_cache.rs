use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use codeint_config::{PluginHostConfig, PluginKind, PluginLimits};
use codeint_model::{LanguagePlugin, LowerError, RepoPath};
use codeint_plugin_host::{
    load_language_plugin, load_language_plugin_with_limits, load_metric_plugin, run_conformance,
};
use tempfile::TempDir;

use crate::common::{
    declaration_for, declaration_with_kind, sample_plugin_wasm, sandbox_probe_wasm,
};

fn config_with_cache(folder: &Path) -> PluginHostConfig {
    PluginHostConfig {
        compiled_plugin_cache: Some(folder.to_path_buf()),
        ..PluginHostConfig::default()
    }
}

fn cache_entries(folder: &Path) -> Vec<PathBuf> {
    let mut entries = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        let Ok(children) = std::fs::read_dir(&next) else {
            continue;
        };
        for child in children.flatten() {
            let path = child.path();
            if path.is_dir() {
                pending.push(path);
            } else if is_compiled_entry(&path) {
                entries.push(path);
            }
        }
    }
    entries.sort();
    entries
}

fn is_compiled_entry(path: &Path) -> bool {
    path.extension().is_none()
}

fn load_sample(folder: &Path) {
    let declaration = declaration_for("sample-mini", sample_plugin_wasm());
    let plugin = load_language_plugin(Path::new("."), &declaration, &config_with_cache(folder))
        .expect("sample plugin loads with a compiled plugin cache");
    assert_eq!(plugin.extensions(), vec!["mini"]);
}

fn copy_folder(from: &Path, to: &Path) {
    for entry in cache_entries(from) {
        let relative = entry.strip_prefix(from).expect("entry inside cache");
        let target = to.join(relative);
        std::fs::create_dir_all(target.parent().expect("entry parent")).expect("create parent");
        std::fs::copy(&entry, &target).expect("copy entry");
    }
}

#[test]
fn a_language_plugin_load_writes_one_compiled_entry() {
    let cache = TempDir::new().expect("cache folder");

    load_sample(cache.path());

    assert_eq!(cache_entries(cache.path()).len(), 1);
}

#[test]
fn a_metric_plugin_load_writes_one_compiled_entry() {
    let cache = TempDir::new().expect("cache folder");
    let wasm = sandbox_probe_wasm("sample_long_functions_plugin.wasm");
    let declaration = declaration_with_kind("long-functions", PluginKind::Metric, &wasm);

    load_metric_plugin(
        Path::new("."),
        &declaration,
        &config_with_cache(cache.path()),
    )
    .expect("metric plugin loads with a compiled plugin cache");

    assert_eq!(cache_entries(cache.path()).len(), 1);
}

#[test]
fn the_conformance_runner_writes_one_compiled_entry() {
    let cache = TempDir::new().expect("cache folder");

    let report = run_conformance(
        PluginKind::Language,
        sample_plugin_wasm(),
        PluginLimits::default(),
        Some(cache.path()),
        &[],
    )
    .expect("conformance report");

    assert!(report.checks.iter().all(|check| check.hint.is_none()));
    assert_eq!(cache_entries(cache.path()).len(), 1);
}

#[cfg(unix)]
#[test]
fn a_fresh_engine_reuses_a_valid_entry_without_rewriting_it() {
    use std::os::unix::fs::MetadataExt;

    let first = TempDir::new().expect("first cache folder");
    load_sample(first.path());
    let second = TempDir::new().expect("second cache folder");
    copy_folder(first.path(), second.path());
    let [entry] = cache_entries(second.path()).try_into().expect("one entry");
    let inode_before = std::fs::metadata(&entry).expect("entry metadata").ino();

    load_sample(second.path());

    let inode_after = std::fs::metadata(&entry).expect("entry metadata").ino();
    assert_eq!(inode_before, inode_after);
}

#[test]
fn a_corrupt_entry_falls_back_to_a_fresh_compile_and_is_rewritten() {
    let first = TempDir::new().expect("first cache folder");
    load_sample(first.path());
    let second = TempDir::new().expect("second cache folder");
    copy_folder(first.path(), second.path());
    let [entry] = cache_entries(second.path()).try_into().expect("one entry");
    std::fs::write(&entry, b"not a compiled plugin").expect("corrupt entry");

    load_sample(second.path());

    let rewritten = std::fs::read(&entry).expect("read entry");
    assert_ne!(rewritten, b"not a compiled plugin");
    assert_eq!(
        rewritten,
        std::fs::read(&cache_entries(first.path())[0]).expect("read original")
    );
}

#[test]
fn concurrent_loads_into_an_empty_folder_all_succeed() {
    let cache = TempDir::new().expect("cache folder");
    let folder = cache.path().to_path_buf();

    let loads: Vec<_> = (0..4)
        .map(|_| {
            let folder = folder.clone();
            thread::spawn(move || load_sample(&folder))
        })
        .collect();
    for load in loads {
        load.join().expect("load thread");
    }

    let entries = cache_entries(&folder);
    assert_eq!(entries.len(), 1);
    assert!(
        std::fs::metadata(&entries[0])
            .expect("entry metadata")
            .len()
            > 0
    );
}

fn assert_loop_hits_its_time_limit(compiled_plugin_cache: Option<&Path>) {
    let wasm = sandbox_probe_wasm("loop_language_plugin.wasm");
    let declaration = declaration_for("loop-lang", &wasm);
    let host_config = PluginHostConfig {
        compiled_plugin_cache: compiled_plugin_cache.map(Path::to_path_buf),
        ..PluginHostConfig::default()
    };
    let limits = PluginLimits {
        memory_mb: 4,
        timeout_ms: 50,
    };
    let plugin =
        load_language_plugin_with_limits(Path::new("."), &declaration, &host_config, limits)
            .expect("loop plugin loads");
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let path = RepoPath::new("src/hang.loop").expect("valid repo path");
        let _ = sender.send(plugin.lower(&path, "LOOP_FOREVER\n", None));
    });
    let outcome = receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the wall-clock limit stops the loop");
    assert!(
        matches!(
            outcome,
            Err(LowerError::TimeLimitExceeded { timeout_ms: 50, .. })
        ),
        "unexpected outcome: {outcome:?}"
    );
}

#[test]
fn the_time_limit_stops_a_cached_plugin_while_an_uncached_plugin_stays_loaded() {
    let cache = TempDir::new().expect("cache folder");
    let declaration = declaration_for("sample-mini", sample_plugin_wasm());
    let _uncached =
        load_language_plugin(Path::new("."), &declaration, &PluginHostConfig::default())
            .expect("sample plugin loads without a cache");

    assert_loop_hits_its_time_limit(Some(cache.path()));
}

#[test]
fn the_time_limit_stops_an_uncached_plugin_while_a_cached_plugin_stays_loaded() {
    let cache = TempDir::new().expect("cache folder");
    let declaration = declaration_for("sample-mini", sample_plugin_wasm());
    let _cached = load_language_plugin(
        Path::new("."),
        &declaration,
        &config_with_cache(cache.path()),
    )
    .expect("sample plugin loads with a cache");

    assert_loop_hits_its_time_limit(None);
}
