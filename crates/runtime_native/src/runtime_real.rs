use crate::{NativeRuntime, RunMetrics, RunReport, RuntimeError};

#[cfg(windows)]
pub(crate) fn run(runtime: &NativeRuntime) -> Result<RunReport, RuntimeError> {
    use crate::services::platform::execution::counters;

    let package = runtime.package.clone();
    let raw = runtime.raw.clone();
    let registry = runtime.registry.clone();
    let startup_boundary = runtime.startup_boundary;
    let graphics = runtime.graphics.clone();
    let stack_size = usize::try_from(package.manifest.runtime.main_stack_size)
        .map_err(|_| RuntimeError::new("main stack", "size", "does not fit host"))?;
    let before = counters();
    let thread = std::thread::Builder::new()
        .name("psxrs-main".to_owned())
        .stack_size(stack_size)
        .spawn(move || {
            crate::services::platform::execution_real::run_thread(
                package,
                raw,
                registry,
                stack_size,
                startup_boundary,
                graphics,
            )
        })
        .map_err(|error| RuntimeError::new("main thread", "spawn", error.to_string()))?;
    let (exit_status, mut trace) = thread
        .join()
        .map_err(|_| RuntimeError::new("main thread", "join", "thread panicked"))??;
    let after = counters();
    trace.push("cleanup:complete".to_owned());
    Ok(RunReport {
        exit_status,
        trace,
        metrics: RunMetrics {
            backend: "native",
            mappings: runtime.package.modules.len(),
            threads_started: 1,
            callbacks: 0,
            faults: after.3.saturating_sub(before.3),
            leaked_mappings: after.0.saturating_sub(before.0),
            leaked_handlers: after.1.saturating_sub(before.1),
            leaked_tls_slots: after.2.saturating_sub(before.2),
        },
    })
}

#[cfg(not(windows))]
pub(crate) fn run(_runtime: &NativeRuntime) -> Result<RunReport, RuntimeError> {
    Err(RuntimeError::new(
        "native execution",
        std::env::consts::OS,
        "unsupported host platform",
    ))
}
