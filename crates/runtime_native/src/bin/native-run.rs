//! Opt-in developer runner for R1 native packages.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use runtime_native::constants::NATIVE_EXEC_ENV;
use runtime_native::{
    Args, NativeRuntime, PackageFiles, RuntimeError, SyntheticHooks, Value, load_package,
};

fn main() -> ExitCode {
    match run() {
        Ok(0) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("native-run error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<u64, RuntimeError> {
    if std::env::var_os(NATIVE_EXEC_ENV).is_none() {
        return Err(RuntimeError::new(
            "native execution",
            NATIVE_EXEC_ENV,
            "explicit opt-in is required",
        ));
    }
    let root = std::env::args_os()
        .nth(1)
        .ok_or_else(|| RuntimeError::new("arguments", "package", "path is required"))?;
    let package = read_package(Path::new(&root))?;
    let manifest_hooks = package.manifest.runtime.clone();
    let thread_entry = required(manifest_hooks.thread_entry, "thread-entry")?;
    let callback = required(manifest_hooks.callback, "callback")?;
    let red_zone_leaf = required(manifest_hooks.red_zone_leaf, "red-zone-leaf")?;
    let mut runtime = NativeRuntime::new(package)?;
    runtime
        .entries_mut()
        .add_host("libFixture", "NID_HOST", Arc::new(host_fixture))?;
    runtime
        .raw_mut()
        .register("syscall", 42, Arc::new(|_| Ok(Value::Integer(77))))?;
    let hooks = SyntheticHooks {
        initializers: manifest_hooks.initializers,
        finalizers: manifest_hooks.finalizers,
        tls_callbacks: manifest_hooks.tls_callbacks,
        main: manifest_hooks.main,
        thread_entry,
        callback,
        red_zone_leaf,
        thread_count: 2,
        stack_size: 1024 * 1024,
        host_library: "libFixture".to_owned(),
        host_nid: "NID_HOST".to_owned(),
        raw_trap: "syscall".to_owned(),
        raw_number: 42,
    };
    let first = runtime.run(&hooks)?;
    let second = runtime.run(&hooks)?;
    if first.trace != second.trace {
        return Err(RuntimeError::new(
            "repeat execution",
            "trace",
            "runs were not deterministic",
        ));
    }
    for line in &first.trace {
        println!("{line}");
    }
    println!(
        "metrics backend={} status={} mappings={} threads={} callbacks={} faults={} leaked-mappings={} leaked-handlers={} leaked-tls={}",
        first.metrics.backend,
        first.exit_status,
        first.metrics.mappings,
        first.metrics.threads_started,
        first.metrics.callbacks,
        first.metrics.faults,
        first.metrics.leaked_mappings,
        first.metrics.leaked_handlers,
        first.metrics.leaked_tls_slots,
    );
    Ok(first.exit_status)
}

fn read_package(root: &Path) -> Result<runtime_native::LoadedPackage, RuntimeError> {
    let manifest_path = root.join("manifest.json");
    let manifest = std::fs::read(&manifest_path).map_err(|error| {
        RuntimeError::new(
            "package read",
            manifest_path.display().to_string(),
            error.to_string(),
        )
    })?;
    let parsed: relinker::NativeManifest = serde_json::from_slice(&manifest).map_err(|error| {
        RuntimeError::new(
            "manifest",
            manifest_path.display().to_string(),
            error.to_string(),
        )
    })?;
    let mut modules = BTreeMap::new();
    for module in &parsed.modules {
        let path = root.join(&module.output);
        let bytes = std::fs::read(&path).map_err(|error| {
            RuntimeError::new(
                "package read",
                path.display().to_string(),
                error.to_string(),
            )
        })?;
        modules.insert(module.output.clone(), bytes);
    }
    load_package(&PackageFiles { manifest, modules })
}

fn host_fixture(args: &dyn Args) -> Result<Value, RuntimeError> {
    let integer = args
        .integer(0)
        .ok_or_else(|| RuntimeError::new("fixture NID", "integer", "argument missing"))?;
    let xmm = args
        .xmm(0)
        .ok_or_else(|| RuntimeError::new("fixture NID", "xmm", "argument missing"))?;
    let stack = args
        .stack(1)
        .ok_or_else(|| RuntimeError::new("fixture NID", "stack", "argument missing"))?;
    if xmm as u64 != 1.25f64.to_bits() {
        return Err(RuntimeError::new(
            "fixture NID",
            "xmm",
            "unexpected argument",
        ));
    }
    Ok(Value::Integer(integer + stack + 100))
}

fn required(value: Option<u64>, name: &str) -> Result<u64, RuntimeError> {
    value.ok_or_else(|| RuntimeError::new("runtime hook", name, "not present in manifest"))
}
