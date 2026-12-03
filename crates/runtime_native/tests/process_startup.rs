#![allow(clippy::expect_used, clippy::panic)]

mod support;

use sha2::{Digest, Sha256};
use std::cell::RefCell;

struct Output {
    integers: Vec<u64>,
    bytes: RefCell<Vec<u8>>,
}

impl os::Args for Output {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), os::RegistryError> {
        assert_eq!(address, 1);
        *self.bytes.borrow_mut() = bytes.to_vec();
        Ok(())
    }
}

fn package(flexible: Option<u64>) -> runtime_native::LoadedPackage {
    let mut files = support::files();
    let mut manifest: relinker::NativeManifest =
        serde_json::from_slice(&files.manifest).expect("manifest");
    let image = files.modules.get_mut("modules/0000.image").expect("image");
    for (at, value) in [
        (0x900, 0x48),
        (0x910, 0x0500_0000),
        (0x940, support::BASE + 0x980),
        (0x980, 0x18),
        (0x990, flexible.map_or(0, |_| support::BASE + 0x9c0)),
        (0x9c0, flexible.unwrap_or(0)),
    ] {
        image[60 + at..68 + at].copy_from_slice(&value.to_le_bytes());
    }
    manifest.runtime.process_parameters = Some(support::BASE + 0x900);
    manifest.modules[0].sha256 = format!("{:x}", Sha256::digest(image));
    files.manifest = manifest.to_json().expect("serialize");
    runtime_native::load_package(&files).expect("load")
}

fn query(registry: &os::Registry, nid: &str, integers: Vec<u64>) -> (u64, Vec<u8>) {
    let args = Output {
        integers,
        bytes: RefCell::new(Vec::new()),
    };
    let result = registry
        .call(os::Call {
            backend: os::Backend::Native,
            thread: 1,
            module: "libkernel",
            nid,
            caller: support::MAIN,
            args: &args,
        })
        .expect("call");
    let os::Value::Integer(value) = result else {
        panic!("integer result");
    };
    (value, args.bytes.into_inner())
}

#[test]
fn native_process_registers_real_module_parameters_and_memory_budget() {
    for flexible in [None, Some(256 << 20)] {
        let package = package(flexible);
        let size = flexible.unwrap_or(448 << 20);
        assert_eq!(
            package.direct_memory_size().expect("direct"),
            (5248 - (size >> 20) - 64) << 20
        );
        let mut registry = os::Registry::default();
        package
            .register_process(&mut registry)
            .expect("process registration");
        assert_eq!(
            query(&registry, "959qrazPIrg", vec![]).0,
            support::BASE + 0x900
        );
        let (result, info) = query(&registry, "f7KBOafysXo", vec![support::MAIN, 0, 1]);
        assert_eq!(result, 0);
        assert_eq!(&info[8..18], b"eboot.bin\0");
        assert_eq!(
            u64::from_le_bytes(info[352..360].try_into().expect("address")),
            support::BASE
        );
        let (result, bytes) = query(&registry, "aNz11fnnzi4", vec![1]);
        assert_eq!(result, 0);
        assert_eq!(
            u64::from_le_bytes(bytes.try_into().expect("budget")),
            size - (64 << 20)
        );
        assert_eq!(
            query(&registry, "f7KBOafysXo", vec![support::BASE - 1, 0, 1]).0,
            0x8002_0003
        );
        assert!(
            registry
                .trace()
                .expect("trace")
                .iter()
                .all(|call| call.backend == os::Backend::Native && call.thread == 1)
        );
    }
}

#[test]
fn malformed_process_pointer_is_rejected_before_registration() {
    let mut package = package(None);
    package.manifest.runtime.process_parameters = Some(1);
    let mut registry = os::Registry::default();
    assert!(
        package
            .register_process(&mut registry)
            .expect_err("unmapped")
            .to_string()
            .contains("outside mapped image")
    );
    assert!(!registry.contains("libkernel", "959qrazPIrg"));
}
