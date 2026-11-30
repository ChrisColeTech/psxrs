#![allow(clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use os::{Args, Backend, Call, Callback, Registry, RegistryError, Value};

struct LiftArgs([u64; 2]);

impl Args for LiftArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }
}

struct NativeArgs(Vec<u64>);

impl Args for NativeArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }
}

struct FixtureCallback(AtomicU64);

impl Callback for FixtureCallback {
    fn call(&self, address: u64, args: &dyn Args) -> Result<Value, RegistryError> {
        if address != 0x2000 {
            return Err(RegistryError::new(
                "fixture callback",
                format!("{address:#x}"),
                "unexpected address",
            ));
        }
        self.0.fetch_add(1, Ordering::SeqCst);
        let value = args
            .integer(0)
            .ok_or_else(|| RegistryError::new("fixture callback", "argument 0", "missing"))?;
        Ok(Value::Integer(value + 1))
    }
}

fn run(backend: Backend, args: &dyn Args) -> (u64, Vec<os::ImportTrace>) {
    let callback = Arc::new(FixtureCallback(AtomicU64::new(0)));
    let target = Arc::clone(&callback);
    let mut registry = Registry::default();
    registry
        .register(
            "libKernel",
            "fixture-add",
            "fixtureAdd",
            Arc::new(move |args| target.call(0x2000, args)),
        )
        .expect("register");
    let value = registry
        .call(Call {
            backend,
            thread: 7,
            module: "libKernel",
            nid: "fixture-add",
            caller: 0x1234,
            args,
        })
        .expect("call");
    assert_eq!(value, Value::Integer(42));
    let unknown = registry
        .call(Call {
            backend,
            thread: 7,
            module: "libKernel",
            nid: "unknown",
            caller: 0x1240,
            args,
        })
        .expect_err("unknown import");
    assert!(unknown.to_string().contains("libKernel:unknown"));
    (
        callback.0.load(Ordering::SeqCst),
        registry.trace().expect("trace"),
    )
}

#[test]
fn both_backends_share_dispatch_state_and_semantic_trace() {
    let (lift_state, lift) = run(Backend::Lift, &LiftArgs([41, 9]));
    let (native_state, native) = run(Backend::Native, &NativeArgs(vec![41, 9]));
    assert_eq!(lift_state, native_state);
    assert_eq!(lift.len(), native.len());
    assert!(
        lift.iter()
            .zip(&native)
            .all(|(left, right)| left.semantic_eq(right))
    );
    assert!(
        lift.iter()
            .zip(&native)
            .all(|(left, right)| left.parity_eq(right))
    );
}

#[test]
fn startup_memory_and_app0_vfs_are_strict() {
    let mut memory = os::GuestMemory::new(64);
    assert_eq!(memory.allocate(3, 1).expect("first allocation"), 0);
    assert_eq!(memory.allocate(8, 8).expect("aligned allocation"), 8);
    assert!(
        memory
            .allocate(1, 3)
            .expect_err("bad alignment")
            .to_string()
            .contains("alignment")
    );
    assert!(
        memory
            .allocate(64, 1)
            .expect_err("out of memory")
            .to_string()
            .contains("unavailable")
    );

    let vfs = os::Vfs::new(std::path::PathBuf::from("game"));
    assert_eq!(
        vfs.host_path("/app0/sce_sys/param.sfo").expect("app0 path"),
        std::path::PathBuf::from("game/sce_sys/param.sfo")
    );
    assert!(
        vfs.host_path("/app0/../secret")
            .expect_err("traversal")
            .to_string()
            .contains("traversal")
    );
    assert!(
        vfs.host_path("/data/file")
            .expect_err("mount")
            .to_string()
            .contains("not configured")
    );
    let isolated = os::Vfs::isolated("game".into(), "save".into(), "temp".into());
    assert_eq!(
        isolated.host_path("/data/file").expect("data"),
        std::path::PathBuf::from("save/file")
    );
    assert_eq!(
        isolated.host_path("/temp/log").expect("temp"),
        std::path::PathBuf::from("temp/log")
    );
}

#[test]
fn ps4_nid_facts_name_implemented_and_unimplemented_calls() {
    assert_eq!(
        os::ps4_name("libSceVideoOut", "Up36PTk687E"),
        Some("sceVideoOutOpen")
    );
    assert_eq!(os::ps4_name("libSceVideoOut", "unknown-nid"), None);
    assert_eq!(os::ps4_name("wrong-library", "Up36PTk687E"), None);
    assert_eq!(
        os::ps4_name("libSceSystemService", "SsC-m-S9JTA"),
        Some("sceSystemServiceParamGetString")
    );
}
