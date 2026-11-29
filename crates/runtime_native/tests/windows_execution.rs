mod support;

#[cfg(windows)]
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use runtime_native::{Args, NativeRuntime, RuntimeError, Value};

#[cfg(windows)]
static EXECUTION: Mutex<()> = Mutex::new(());

#[cfg(windows)]
#[test]
fn opt_in_synthetic_package_runs_twice_without_runtime_resources() {
    if std::env::var_os(runtime_native::constants::NATIVE_EXEC_ENV).is_none() {
        return;
    }
    let _guard = EXECUTION.lock().expect("serialize native execution");
    let mut runtime = NativeRuntime::new(support::package()).expect("runtime");
    runtime
        .entries_mut()
        .add_host("libFixture", "NID_HOST", Arc::new(host_call))
        .expect("host NID");
    runtime
        .raw_mut()
        .register(
            "syscall",
            42,
            Arc::new(|args| {
                assert_eq!(args.integer(0), Some(13));
                Ok(Value::Integer(77))
            }),
        )
        .expect("raw fixture");
    let hooks = support::hooks();
    let first = runtime.run(&hooks).expect("first execution");
    let second = runtime.run(&hooks).expect("second execution");
    assert_eq!(first, second);
    assert_eq!(first.exit_status, 0);
    assert_eq!(first.metrics.backend, "native");
    assert_eq!(first.metrics.threads_started, 2);
    assert_eq!(first.metrics.leaked_mappings, 0);
    assert_eq!(first.metrics.leaked_handlers, 0);
    assert_eq!(first.metrics.leaked_tls_slots, 0);
    assert_eq!(
        first.trace.first().map(String::as_str),
        Some("backend:native")
    );
    assert_eq!(
        first.trace.last().map(String::as_str),
        Some("cleanup:complete")
    );
    assert!(
        first
            .trace
            .iter()
            .any(|line| line == "thread:0:tls-isolated")
    );
    assert!(
        first
            .trace
            .iter()
            .any(|line| line == "thread:1:tls-isolated")
    );
    assert!(first.trace.iter().any(|line| line == "thread:0:callback"));
    assert!(first.trace.iter().any(|line| line == "thread:1:red-zone"));
    eprintln!("{}", first.trace.join("\n"));
}

#[cfg(windows)]
#[test]
fn opt_in_developer_runner_executes_the_package() {
    if std::env::var_os(runtime_native::constants::NATIVE_EXEC_ENV).is_none() {
        return;
    }
    let _guard = EXECUTION.lock().expect("serialize native execution");
    let root = std::env::temp_dir().join(format!("psxrs-r2-runner-{}", std::process::id()));
    let module_dir = root.join("modules");
    std::fs::create_dir_all(&module_dir).expect("create fixture directory");
    let files = support::files();
    std::fs::write(root.join("manifest.json"), files.manifest).expect("write manifest");
    for (name, bytes) in files.modules {
        std::fs::write(root.join(name), bytes).expect("write module");
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_native-run"))
        .arg(&root)
        .env(runtime_native::constants::NATIVE_EXEC_ENV, "1")
        .output()
        .expect("run native-run");
    std::fs::remove_dir_all(&root).expect("remove fixture directory");
    assert!(output.status.success(), "status {:?}", output.status);
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 runner output");
    assert!(stdout.contains("backend:native"));
    assert!(stdout.contains("thread:0:nid:117"));
    assert!(stdout.contains("thread:1:tls-isolated"));
    assert!(stdout.contains("status=0"));
    assert!(stdout.contains("leaked-mappings=0 leaked-handlers=0 leaked-tls=0"));
}

#[cfg(windows)]
#[test]
fn injected_runtime_failure_unwinds_before_a_clean_rerun() {
    if std::env::var_os(runtime_native::constants::NATIVE_EXEC_ENV).is_none() {
        return;
    }
    let _guard = EXECUTION.lock().expect("serialize native execution");
    let mut failed = NativeRuntime::new(support::package()).expect("failed runtime");
    failed
        .entries_mut()
        .add_host(
            "libFixture",
            "NID_HOST",
            Arc::new(|_| Err(RuntimeError::new("injected fault", "NID_HOST", "test"))),
        )
        .expect("failing host NID");
    failed
        .raw_mut()
        .register("syscall", 42, Arc::new(|_| Ok(Value::Integer(77))))
        .expect("failed-run raw fixture");
    assert!(
        failed
            .run(&support::hooks())
            .expect_err("injected failure")
            .to_string()
            .contains("injected fault")
    );

    let mut clean = NativeRuntime::new(support::package()).expect("clean runtime");
    clean
        .entries_mut()
        .add_host("libFixture", "NID_HOST", Arc::new(host_call))
        .expect("clean host NID");
    clean
        .raw_mut()
        .register("syscall", 42, Arc::new(|_| Ok(Value::Integer(77))))
        .expect("clean raw fixture");
    let report = clean.run(&support::hooks()).expect("clean rerun");
    assert_eq!(report.metrics.leaked_mappings, 0);
    assert_eq!(report.metrics.leaked_handlers, 0);
    assert_eq!(report.metrics.leaked_tls_slots, 0);
}

#[cfg(windows)]
fn host_call(args: &dyn Args) -> Result<Value, RuntimeError> {
    let thread = args
        .integer(0)
        .ok_or_else(|| RuntimeError::new("host fixture", "integer 0", "missing"))?;
    if args.integer(5) != Some(11)
        || args.xmm(0) != Some(1.25f64.to_bits() as u128)
        || args.stack(1) != Some(17)
    {
        return Err(RuntimeError::new(
            "host fixture",
            "arguments",
            "integer, XMM or stack value differed",
        ));
    }
    Ok(Value::Integer(100 + thread))
}

#[cfg(not(windows))]
#[test]
fn windows_execution_is_not_enabled_on_other_platforms() {
    assert!(std::env::var_os(runtime_native::constants::NATIVE_EXEC_ENV).is_none());
}
