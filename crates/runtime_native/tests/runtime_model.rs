mod support;

use std::sync::Arc;

use relinker::{ImportPlan, ImportResolution, NativeManifest};
use runtime_native::{
    Args, EntryTable, FaultKind, FaultReport, NativeArgs, NativeReturn, NativeRuntime,
    RawDispatcher, Value, load_package,
};

#[test]
fn native_args_use_shared_os_registry() {
    let mut registry = runtime_native::Registry::default();
    registry
        .register(
            "libKernel",
            "shared",
            "sharedCall",
            Arc::new(|args| {
                Ok(runtime_native::Value::Integer(
                    args.integer(0).unwrap_or(0) + 1,
                ))
            }),
        )
        .expect("register");
    let args = runtime_native::NativeArgs::new(vec![41], Vec::new(), Vec::new());
    let value = registry
        .call(runtime_native::Call {
            backend: runtime_native::Backend::Native,
            thread: 1,
            module: "libKernel",
            nid: "shared",
            caller: 0x1000,
            args: &args,
        })
        .expect("call");
    assert_eq!(value, runtime_native::Value::Integer(42));
    assert_eq!(registry.trace().expect("trace").len(), 1);

    registry.clear_trace().expect("clear trace");
    let mut entries = EntryTable::default();
    entries
        .add_shared("libKernel", "shared", registry.clone())
        .expect("bind shared registry");
    assert_eq!(
        entries
            .call_host("libKernel", "shared", &args)
            .expect("native shared call"),
        Value::Integer(42)
    );
    let trace = registry.trace().expect("native trace");
    assert_eq!(trace.len(), 1);
    assert_eq!(trace[0].backend, runtime_native::Backend::Native);
}

#[test]
fn argument_view_reads_sysv_register_xmm_and_stack_shapes() {
    let args = NativeArgs::new(vec![2, 3], vec![1.25f64.to_bits() as u128], vec![5, 7]);
    assert_eq!(args.integer(1), Some(3));
    assert_eq!(args.xmm(0), Some(1.25f64.to_bits() as u128));
    assert_eq!(args.stack(1), Some(7));
    assert_eq!(args.stack(2), None);
    let mut returned = NativeReturn::default();
    returned.write(Value::Integer(42));
    assert_eq!(returned.rax, 42);
    returned.write(Value::Float(2.5));
    assert_eq!(returned.xmm0, 2.5f64.to_bits() as u128);
}

#[test]
fn bundled_exports_precede_host_functions_and_missing_nids_are_named() {
    let mut entries = support::package().entries().expect("entry table");
    entries
        .add_host(
            "libFixture",
            "NID_GUEST",
            Arc::new(|_| Ok(Value::Integer(9))),
        )
        .expect("host shadow entry");
    assert_eq!(
        entries
            .guest_address("libFixture", "NID_GUEST")
            .expect("bundled entry"),
        support::THREAD
    );
    let error = entries
        .guest_address("libMissing", "NID_NONE")
        .expect_err("missing NID");
    assert!(error.to_string().contains("libMissing:NID_NONE"));
}

#[test]
fn host_and_raw_dispatch_return_values_and_name_unknown_numbers() {
    let args = NativeArgs::new(vec![11], Vec::new(), Vec::new());
    let mut entries = EntryTable::default();
    entries
        .add_host(
            "libHost",
            "NID_ADD",
            Arc::new(|args| Ok(Value::Integer(args.integer(0).unwrap_or(0) + 1))),
        )
        .expect("host function");
    assert_eq!(
        entries
            .call_host("libHost", "NID_ADD", &args)
            .expect("host call"),
        Value::Integer(12)
    );
    let raw = RawDispatcher::default();
    let error = raw.call("int", 0x80, &args).expect_err("unknown raw trap");
    assert!(error.to_string().contains("int:128"));
}

#[test]
fn malformed_packages_and_runtime_limits_fail_before_execution() {
    let mut files = support::files();
    files.modules.get_mut("modules/0000.image").unwrap()[0] = 0;
    assert!(
        load_package(&files)
            .expect_err("bad hash")
            .to_string()
            .contains("SHA-256")
    );

    let mut hooks = support::hooks();
    hooks.stack_size = 1;
    let runtime = NativeRuntime::new(support::package()).expect("runtime");
    assert!(
        runtime
            .run(&hooks)
            .expect_err("small stack")
            .to_string()
            .contains("stack")
    );
    hooks = support::hooks();
    hooks.thread_count = 0;
    assert!(
        runtime
            .run(&hooks)
            .expect_err("zero threads")
            .to_string()
            .contains("guest threads")
    );
    hooks = support::hooks();
    hooks.tls_callbacks[0] = 1;
    assert!(
        runtime
            .run(&hooks)
            .expect_err("invalid callback")
            .to_string()
            .contains("runtime hook")
    );
}

#[test]
fn malformed_manifest_mapping_import_tls_and_fallback_are_named() {
    let mut invalid_json = support::files();
    invalid_json.manifest = b"{".to_vec();
    assert!(
        load_package(&invalid_json)
            .expect_err("bad JSON")
            .to_string()
            .contains("manifest.json")
    );

    let mut overlap = support::files();
    let mut manifest = decode(&overlap);
    let mut duplicate = manifest.modules[0].clone();
    duplicate.path = "sce_module/overlap.prx".to_owned();
    duplicate.output = "modules/0001.image".to_owned();
    manifest.modules.push(duplicate);
    overlap.modules.insert(
        "modules/0001.image".to_owned(),
        overlap.modules["modules/0000.image"].clone(),
    );
    encode(&mut overlap, &manifest);
    assert!(
        load_package(&overlap)
            .expect_err("overlap")
            .to_string()
            .contains("overlapping")
    );

    let mut malformed = support::files();
    let mut manifest = decode(&malformed);
    let import = ImportPlan {
        requester: "eboot.bin".to_owned(),
        slot: 0x1000,
        nid: "NID_DUP".to_owned(),
        library: "libFixture".to_owned(),
        resolution: ImportResolution::Missing,
        provider: None,
        symbol_kind: 2,
        relocation_kind: 7,
        addend: 0,
    };
    manifest.imports = vec![import.clone(), import];
    encode(&mut malformed, &manifest);
    assert!(
        load_package(&malformed)
            .expect_err("duplicate import")
            .to_string()
            .contains("manifest import")
    );

    let mut malformed = support::files();
    let mut manifest = decode(&malformed);
    manifest.modules[0].tls_slot = Some(1);
    encode(&mut malformed, &manifest);
    assert!(
        load_package(&malformed)
            .expect_err("bad TLS")
            .to_string()
            .contains("module TLS")
    );

    let mut malformed = support::files();
    let mut manifest = decode(&malformed);
    manifest.fallbacks[0].veh_class = "invented-fault".to_owned();
    encode(&mut malformed, &manifest);
    assert!(
        load_package(&malformed)
            .expect_err("bad fallback")
            .to_string()
            .contains("unknown VEH class")
    );
}

#[test]
fn fault_reports_are_backend_named_and_bounded() {
    let report = FaultReport::guest(
        FaultKind::AccessViolation,
        support::MAIN,
        Some(1),
        None,
        "eboot.bin",
    );
    assert_eq!(report.backend, "native");
    assert_eq!(report.module, "eboot.bin");
}

#[allow(clippy::expect_used)]
fn decode(files: &runtime_native::PackageFiles) -> NativeManifest {
    serde_json::from_slice(&files.manifest).expect("decode manifest")
}

#[allow(clippy::expect_used)]
fn encode(files: &mut runtime_native::PackageFiles, manifest: &NativeManifest) {
    files.manifest = manifest.to_json().expect("encode manifest");
}
