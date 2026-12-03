#![allow(clippy::expect_used)]
mod support;

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, RegistryError, Surface};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// CPU-only graphics recorder: never creates gpu::Host or a device/window.
#[derive(Default)]
struct Sink {
    submits: AtomicU64,
    defaults: AtomicU64,
    done: AtomicU64,
}
impl GraphicsHost for Sink {
    fn register_surface(&self, _: &Surface) -> Result<(), RegistryError> {
        Ok(())
    }
    fn present(&self, _: Option<&Surface>, _: &dyn GuestAccess) -> Result<(), RegistryError> {
        Err(RegistryError::new(
            "test sink",
            "present",
            "not used by this fixture",
        ))
    }
    fn submit(
        &self,
        pairs: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        assert_eq!(pairs.len(), 1);
        let mut bytes = [0; 4];
        memory.read(pairs[0].0.address, &mut bytes)?;
        assert_eq!(u32::from_le_bytes(bytes), 0x12345678);
        self.submits.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    }
    fn execute(&self, words: &[u32], _: &dyn GuestAccess) -> Result<(), RegistryError> {
        assert!(words.len() > 2, "shared driver supplied its real defaults");
        self.defaults.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn frame_done(&self) -> Result<(), RegistryError> {
        self.done.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn fixture() -> runtime_native::NativeRuntime {
    let mut files = support::files();
    let mut manifest: relinker::NativeManifest =
        serde_json::from_slice(&files.manifest).expect("manifest");
    let mut code = vec![
        0x48, 0x83, 0xec, 8, 0x31, 0xff, 0x31, 0xf6, 0x31, 0xd2, 0x31, 0xc9,
    ];
    emit_call(&mut code, 0x800);
    code.extend([0xbf, 1, 0, 0, 0, 0x48, 0xbe]);
    code.extend((support::BASE + 0xa00).to_le_bytes());
    code.extend([0x48, 0xba]);
    code.extend((support::BASE + 0xa08).to_le_bytes());
    code.extend([0x31, 0xc9, 0x45, 0x31, 0xc0]);
    emit_call(&mut code, 0x808);
    emit_call(&mut code, 0x810);
    code.extend([0x48, 0x83, 0xc4, 8, 0x31, 0xc0, 0xc3]);
    let image = files.modules.get_mut("modules/0000.image").expect("image");
    image[60 + 0x30..60 + 0x30 + code.len()].copy_from_slice(&code);
    image[60 + 0x900..60 + 0x980].fill(0);
    for (offset, value) in [
        (0x900, 0x18u64),
        (0x910, 0x05000000),
        (0xa00, support::BASE + 0xb00),
        (0xa08, 4),
        (0xb00, 0x12345678),
    ] {
        image[60 + offset..68 + offset].copy_from_slice(&value.to_le_bytes());
    }
    let template = manifest.imports[1].clone();
    manifest.imports = [
        ("libSceVideoOut", "Up36PTk687E"),
        ("libSceGnmDriver", "zwY0YV91TTI"),
        ("libSceGnmDriver", "yvZ73uQUqrk"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (library, nid))| relinker::ImportPlan {
        slot: support::BASE + 0x800 + index as u64 * 8,
        library: library.to_owned(),
        nid: nid.to_owned(),
        ..template.clone()
    })
    .collect();
    manifest.patches.clear();
    manifest.modules[0].tls_slot = None;
    manifest.modules[0].sha256 = format!("{:x}", Sha256::digest(image));
    manifest.runtime.initializers.clear();
    manifest.runtime.process_parameters = Some(support::BASE + 0x900);
    files.manifest = manifest.to_json().expect("serialize");
    let mut runtime =
        runtime_native::NativeRuntime::new(runtime_native::load_package(&files).expect("package"))
            .expect("runtime");
    runtime.continue_past_startup();
    runtime
}

fn emit_call(code: &mut Vec<u8>, slot: usize) {
    let displacement = slot as i32 - (0x30 + code.len() as i32 + 6);
    code.extend([0xff, 0x15]);
    code.extend(displacement.to_le_bytes());
}

#[test]
fn native_graphics_dispatch_and_factory_lifetime_are_cpu_only() {
    if std::env::var_os(runtime_native::constants::NATIVE_EXEC_ENV).is_none() {
        return;
    }
    let held: Arc<Mutex<Option<Arc<dyn GuestAccess>>>> = Arc::default();
    for fail_factory in [true, false, false] {
        let mut runtime = fixture();
        let kernel = os::register_kernel_with(runtime.registry_mut(), 1 << 30, os::silent_audio())
            .expect("kernel");
        let sink = Arc::new(Sink::default());
        let capture = held.clone();
        let target = sink.clone();
        runtime.set_graphics(
            kernel,
            Arc::new(move |memory| {
                let mut byte = [0];
                memory.read(support::MAIN, &mut byte)?;
                assert_eq!(byte, [0x48], "mapping precedes device factory");
                *capture.lock().expect("capture") = Some(memory);
                if fail_factory {
                    return Err(RegistryError::new("test", "device", "injected failure"));
                }
                Ok(target.clone())
            }),
        );
        let result = runtime.run_real();
        if fail_factory {
            assert!(
                result
                    .expect_err("factory failed")
                    .to_string()
                    .contains("injected failure")
            );
        } else {
            let report = result.expect("native run");
            assert_eq!(report.exit_status, 0);
            assert_eq!(
                (
                    report.metrics.leaked_mappings,
                    report.metrics.leaked_handlers,
                    report.metrics.leaked_tls_slots
                ),
                (0, 0, 0)
            );
            assert_eq!(sink.submits.load(Ordering::SeqCst), 1);
            assert_eq!(sink.defaults.load(Ordering::SeqCst), 1);
            assert_eq!(sink.done.load(Ordering::SeqCst), 1);
            let trace = runtime.registry_mut().trace().expect("trace");
            assert!(
                trace
                    .iter()
                    .any(|call| call.name.as_deref() == Some("sceVideoOutOpen")
                        && call.result == os::TraceResult::Return("integer:0x1".to_owned()))
            );
        }
        let memory = held
            .lock()
            .expect("held")
            .take()
            .expect("factory captured memory");
        assert!(
            memory.read(support::MAIN, &mut [0]).is_err(),
            "closed after success/failure"
        );
    }
}
