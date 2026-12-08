#![cfg(windows)]
#![allow(clippy::expect_used)]

//! Opt-in Windows execution proof for lifecycle-stop teardown: a guest worker
//! blocks in a real `scePthreadCondWait` HLE while guest main returns; the
//! session drop must break the waiter by name, end the worker, and free every
//! counted runtime resource without a hang or a trap.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use relinker::{
    ImportPlan, ImportResolution, ModuleManifest, NativeManifest, RuntimeHooks, SegmentManifest,
};
use runtime_native::{LoadedPackage, NativeRuntime, PackageFiles, load_package};
use sha2::{Digest, Sha256};

const BASE: u64 = 0x0000_0600_0000_0000;
const MAIN: u64 = BASE + 0x30;
const SLOT: u64 = BASE + 0x808;

#[cfg(windows)]
#[test]
fn opt_in_lifecycle_stop_breaks_a_blocked_worker_and_frees_the_session() {
    if std::env::var_os(runtime_native::constants::NATIVE_EXEC_ENV).is_none() {
        return;
    }
    let mut runtime = NativeRuntime::new(package()).expect("runtime");
    runtime.continue_past_startup();
    runtime_native::register_startup(runtime.registry_mut(), 0x0001_2000_0000)
        .expect("register startup HLE");
    let registry_handle = runtime.registry_mut().clone();
    let spawned = Arc::new(AtomicBool::new(false));
    let spawn_flag = Arc::clone(&spawned);
    let entry = MAIN;
    runtime
        .registry_mut()
        .register(
            "libFixture",
            "NID_STOP",
            "fixtureLifecycleStop",
            Arc::new(move |args| {
                if !spawn_flag.swap(true, Ordering::SeqCst) {
                    args.guest_call(os::GuestCall::Spawn(os::GuestThreadContext {
                        entry,
                        argument: 0,
                        stack_size: 1 << 20,
                        detached: false,
                        priority: 700,
                        name: "lifecycle-blocker".to_owned(),
                    }))?;
                    return Ok(os::Value::Integer(0));
                }
                block_in_condition_wait(args, &registry_handle)
            }),
        )
        .expect("register stop fixture");
    let report = runtime.run_real().expect("real run ends by itself");
    assert_eq!(report.exit_status, 0);
    assert!(report.trace.iter().any(|line| line == "cleanup:complete"));
    assert_eq!(report.metrics.leaked_mappings, 0);
    assert_eq!(report.metrics.leaked_handlers, 0);
    assert_eq!(report.metrics.leaked_tls_slots, 0);
    drop(spawned);
}

#[cfg(windows)]
struct Overlay<'a> {
    integers: Vec<u64>,
    inner: &'a dyn os::Args,
}

#[cfg(windows)]
impl os::Args for Overlay<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), os::RegistryError> {
        self.inner.read_memory(address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), os::RegistryError> {
        self.inner.write_memory(address, bytes)
    }

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        protection: u32,
        flags: u64,
        physical: u64,
        alignment: u64,
    ) -> Result<u64, os::RegistryError> {
        self.inner
            .map_memory(hint, size, protection, flags, physical, alignment)
    }

    fn thread_pointer(&self) -> Option<u64> {
        self.inner.thread_pointer()
    }

    fn guest_call(&self, call: os::GuestCall) -> Result<os::GuestCallResult, os::RegistryError> {
        self.inner.guest_call(call)
    }
}

#[cfg(windows)]
fn block_in_condition_wait(
    args: &dyn os::Args,
    registry: &os::Registry,
) -> Result<os::Value, os::RegistryError> {
    let base = args.map_memory(0, 0x1000, 3, 0, 0, 0x10000)?;
    let call = |nid: &'static str, integers: Vec<u64>| {
        let overlay = Overlay {
            integers,
            inner: args,
        };
        registry.call(os::Call {
            backend: os::Backend::Native,
            thread: 0,
            module: "libkernel",
            nid,
            caller: 0,
            args: &overlay,
        })
    };
    call("cmo1RIYva9o", vec![base, 0])?;
    call("2Tb92quprl0", vec![base + 8, 0])?;
    call("9UK1vLZQft4", vec![base])?;
    call("WKAXJ4XBPQ4", vec![base + 8, base])?;
    Ok(os::Value::Integer(0))
}

fn package() -> LoadedPackage {
    load_package(&files()).expect("load fixture package")
}

fn files() -> PackageFiles {
    let mut code = vec![0x90; 0x1000];
    code[0x30..0x36].copy_from_slice(&[0xFF, 0x15, 0xD2, 0x07, 0x00, 0x00]);
    code[0x36..0x39].copy_from_slice(&[0x31, 0xC0, 0xC3]);
    let mut image = Vec::new();
    image.extend_from_slice(b"PSXNAT3\0");
    image.extend_from_slice(&BASE.to_le_bytes());
    image.extend_from_slice(&MAIN.to_le_bytes());
    image.extend_from_slice(&1u32.to_le_bytes());
    image.extend_from_slice(&BASE.to_le_bytes());
    image.extend_from_slice(&(code.len() as u64).to_le_bytes());
    image.extend_from_slice(&(code.len() as u64).to_le_bytes());
    image.extend_from_slice(&7u32.to_le_bytes());
    image.extend_from_slice(&0u32.to_le_bytes());
    image.extend_from_slice(&code);
    let manifest = manifest(hash(&image));
    let manifest = manifest.to_json().expect("serialize fixture manifest");
    PackageFiles {
        manifest,
        modules: BTreeMap::from([("modules/0000.image".to_owned(), image)]),
    }
}

fn manifest(sha256: String) -> NativeManifest {
    NativeManifest {
        schema: 1,
        backend: "native".to_owned(),
        console: "PS4".to_owned(),
        title: "X5 Lifecycle Stop Fixture".to_owned(),
        title_id: "X5STOP001".to_owned(),
        image_sha256: String::new(),
        modules: vec![ModuleManifest {
            path: "eboot.bin".to_owned(),
            main: true,
            original_base: BASE,
            selected_base: BASE,
            entry: MAIN,
            tls_slot: None,
            tls: None,
            initializer: None,
            finalizer: None,
            output: "modules/0000.image".to_owned(),
            sha256,
            segments: vec![SegmentManifest {
                address: BASE,
                size: 0x1000,
                flags: 7,
            }],
            eh_frame: None,
            late: None,
        }],
        exports: vec![],
        imports: vec![ImportPlan {
            requester: "eboot.bin".to_owned(),
            slot: SLOT,
            nid: "NID_STOP".to_owned(),
            library: "libFixture".to_owned(),
            resolution: ImportResolution::Missing,
            provider: None,
            symbol_kind: 2,
            relocation_kind: 7,
            addend: 0,
        }],
        patches: vec![],
        fallbacks: vec![],
        runtime: RuntimeHooks {
            initializers: vec![],
            finalizers: vec![],
            tls_callbacks: vec![],
            main: MAIN,
            thread_entry: None,
            callback: None,
            red_zone_leaf: None,
            process_parameters: None,
            main_stack_size: 1 << 20,
            boundary: None,
            guest: Default::default(),
        },
    }
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
