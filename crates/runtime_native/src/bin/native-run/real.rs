use std::path::Path;

use runtime_native::{LoadedPackage, NativeRuntime, RuntimeError, Vfs};

pub(super) fn run(package: LoadedPackage) -> Result<u64, RuntimeError> {
    let app0 = environment_path("PSXRS_APP0", "real app0 folder is required")?;
    let evidence = environment_path("PSXRS_RUN_ROOT", "isolated root is required")?;
    let direct_memory_size = package.direct_memory_size()?;
    let host_imports: Vec<_> = package
        .manifest
        .imports
        .iter()
        .filter(|import| import.resolution != relinker::ImportResolution::BundledGuest)
        .filter(|import| import.symbol_kind == 2)
        .map(|import| (import.library.clone(), import.nid.clone()))
        .collect();
    let first_vfs = prepare_vfs(&app0, &evidence.join("run-1"))?;
    let mut first_runtime = runtime(
        package.clone(),
        direct_memory_size,
        &host_imports,
        first_vfs,
    )?;
    let first = first_runtime.run_real()?;
    let first_imports = trace(&mut first_runtime, "first")?;
    drop(first_runtime);
    let second_vfs = prepare_vfs(&app0, &evidence.join("run-2"))?;
    let mut second_runtime = runtime(package, direct_memory_size, &host_imports, second_vfs)?;
    let second = second_runtime.run_real()?;
    let second_imports = trace(&mut second_runtime, "second")?;
    let equal = first_imports.len() == second_imports.len()
        && first_imports
            .iter()
            .zip(&second_imports)
            .all(|(left, right)| left.semantic_eq(right));
    if first.trace != second.trace || !equal {
        let difference = first_imports
            .iter()
            .zip(&second_imports)
            .find(|(left, right)| !left.semantic_eq(right))
            .map_or_else(
                || {
                    format!(
                        "counts {} and {}",
                        first_imports.len(),
                        second_imports.len()
                    )
                },
                |(left, right)| format!("first={left:?} second={right:?}"),
            );
        return Err(RuntimeError::new(
            "repeat execution",
            "semantic trace",
            difference,
        ));
    }
    for line in &first.trace {
        println!("{line}");
    }
    for entry in &first_imports {
        let json = serde_json::to_string(entry)
            .map_err(|error| RuntimeError::new("import trace", "JSON", error.to_string()))?;
        println!("import-json:{json}");
    }
    println!(
        "metrics backend={} status={} mappings={} threads={} faults={} leaked-mappings={} leaked-handlers={} leaked-tls={}",
        first.metrics.backend,
        first.exit_status,
        first.metrics.mappings,
        first.metrics.threads_started,
        first.metrics.faults,
        first.metrics.leaked_mappings,
        first.metrics.leaked_handlers,
        first.metrics.leaked_tls_slots,
    );
    Ok(first.exit_status)
}

fn runtime(
    package: LoadedPackage,
    direct_memory_size: u64,
    host_imports: &[(String, String)],
    vfs: Vfs,
) -> Result<NativeRuntime, RuntimeError> {
    let mut registry = os::Registry::default();
    os::register_kernel_with(&mut registry, direct_memory_size, os::silent_audio()).map_err(
        |error| RuntimeError::new("OS startup registry", "registration", error.to_string()),
    )?;
    package.register_process(&mut registry)?;
    os::register_files(&mut registry, vfs.clone())
        .and_then(|()| os::register_np_trophy(&mut registry, vfs.clone()))
        .and_then(|()| os::register_app_parameters(&mut registry, vfs.clone()))
        .and_then(|()| os::register_playgo(&mut registry, vfs.clone(), os::SYSTEM_LANGUAGE))
        .map_err(|error| {
            RuntimeError::new("OS file registry", "registration", error.to_string())
        })?;
    let mut runtime = NativeRuntime::new(package)?;
    if std::env::var_os("PSXRS_X5_CONTINUE").is_some() {
        runtime.continue_past_startup();
    }
    runtime.set_vfs(vfs);
    *runtime.registry_mut() = registry;
    for (library, nid) in host_imports {
        if !runtime.registry_mut().contains(library, nid) {
            let name = os::nid_name(library, nid).unwrap_or(nid);
            runtime
                .registry_mut()
                .register_unimplemented(library, nid, name)
                .map_err(|error| {
                    RuntimeError::new("OS registry", format!("{library}:{nid}"), error.to_string())
                })?;
        }
    }
    Ok(runtime)
}

fn prepare_vfs(app0: &Path, root: &Path) -> Result<Vfs, RuntimeError> {
    let executable = app0.join("eboot.bin");
    if !executable.is_file() {
        return Err(RuntimeError::new(
            "VFS",
            executable.display().to_string(),
            "owned app0 does not contain eboot.bin",
        ));
    }
    let data = root.join("data");
    let temp = root.join("temp");
    std::fs::create_dir_all(&data)
        .and_then(|_| std::fs::create_dir_all(&temp))
        .map_err(|error| RuntimeError::new("VFS", root.display().to_string(), error.to_string()))?;
    Ok(Vfs::isolated(app0.to_path_buf(), data, temp))
}

fn environment_path(name: &str, detail: &str) -> Result<std::path::PathBuf, RuntimeError> {
    std::env::var_os(name)
        .map(std::path::PathBuf::from)
        .ok_or_else(|| RuntimeError::new("VFS", name, detail))
}

fn trace(
    runtime: &mut NativeRuntime,
    run: &str,
) -> Result<Vec<runtime_native::ImportTrace>, RuntimeError> {
    runtime
        .registry_mut()
        .trace()
        .map_err(|error| RuntimeError::new("import trace", run, error.to_string()))
}
