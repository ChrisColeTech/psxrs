#![allow(clippy::expect_used)]

use std::sync::Mutex;

use os::{Args, Backend, Call, Registry, RegistryError, Value};

const MAP: &str = "IWIBBdTHit4";
const AVAILABLE: &str = "aNz11fnnzi4";
const UNMAP: &str = "cQke9UuBQOk";
const PAGE: u64 = 0x4000;
const INVALID: u64 = 0x8002_0016;
const HEAP: u64 = 0x8_9000_0000;

/// One word of guest memory (the hint in, the address or the size out), mappings placed at
/// their hint, and a record of what was unmapped.
#[derive(Default)]
struct Guest {
    word: Mutex<u64>,
    unmapped: Mutex<Vec<(u64, u64)>>,
}

struct Query<'a>(&'a Guest, Vec<u64>);

impl Args for Query<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.copy_from_slice(&self.0.word.lock().expect("word").to_le_bytes());
        Ok(())
    }

    fn write_memory(&self, _: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        *self.0.word.lock().expect("word") = u64::from_le_bytes(bytes.try_into().expect("8"));
        Ok(())
    }

    fn map_memory(
        &self,
        hint: u64,
        _: u64,
        _: u32,
        _: u64,
        _: u64,
        _: u64,
    ) -> Result<u64, RegistryError> {
        Ok(hint)
    }

    fn unmap_memory(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.0.unmapped.lock().expect("list").push((address, size));
        Ok(())
    }
}

fn call(registry: &Registry, guest: &Guest, nid: &str, integers: Vec<u64>) -> Result<u64, String> {
    let args = Query(guest, integers);
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libkernel",
        nid,
        caller: 0x4000,
        args: &args,
    };
    match registry.call(call) {
        Ok(Value::Integer(value)) => Ok(value),
        Ok(Value::Float(value)) => Ok(value.to_bits()),
        Err(error) => Err(error.to_string()),
    }
}

/// 64 MiB reserved plus eight pages of budget, six of them mapped at `HEAP`.
fn mapped() -> (Registry, Guest) {
    let mut registry = Registry::default();
    os::register_flexible_memory(&mut registry, (64 << 20) + 8 * PAGE).expect("flexible");
    let guest = Guest::default();
    *guest.word.lock().expect("word") = HEAP;
    let map = call(&registry, &guest, MAP, vec![0x1000, 6 * PAGE, 3, 0]);
    assert_eq!(map, Ok(0));
    (registry, guest)
}

fn available(registry: &Registry, guest: &Guest) -> u64 {
    assert_eq!(call(registry, guest, AVAILABLE, vec![0x1000]), Ok(0));
    *guest.word.lock().expect("word")
}

/// Unmapping the middle of a flexible mapping takes whole pages out of the guest's memory
/// (the address rounded down, the length up), gives their budget back and keeps both ends,
/// which can be unmapped later; a zero length is EINVAL and unmaps nothing.
#[test]
fn an_unmapped_range_leaves_the_guest_and_frees_its_budget() {
    let (registry, guest) = mapped();
    assert_eq!(available(&registry, &guest), 2 * PAGE);
    assert_eq!(call(&registry, &guest, UNMAP, vec![HEAP, 0]), Ok(INVALID));
    let inside = vec![HEAP + PAGE + 0x10, PAGE + 1];
    assert_eq!(call(&registry, &guest, UNMAP, inside), Ok(0));
    let unmapped = guest.unmapped.lock().expect("list").clone();
    assert_eq!(unmapped, [(HEAP + PAGE, 2 * PAGE)]);
    assert_eq!(available(&registry, &guest), 4 * PAGE);
    assert_eq!(call(&registry, &guest, UNMAP, vec![HEAP, PAGE]), Ok(0));
    let tail = vec![HEAP + 3 * PAGE, 3 * PAGE];
    assert_eq!(call(&registry, &guest, UNMAP, tail), Ok(0));
    assert_eq!(available(&registry, &guest), 8 * PAGE);
}

/// A range that is not wholly flexible memory (it runs past the mapping, or was unmapped
/// already) fails by name and unmaps nothing.
#[test]
fn a_range_outside_flexible_memory_fails_by_name() {
    let (registry, guest) = mapped();
    let past = call(&registry, &guest, UNMAP, vec![HEAP + 5 * PAGE, 2 * PAGE]);
    let reason = past.expect_err("past the mapping");
    assert!(reason.contains("sceKernelMunmap"), "{reason}");
    assert!(reason.contains("not wholly flexible memory"), "{reason}");
    assert_eq!(call(&registry, &guest, UNMAP, vec![HEAP, PAGE]), Ok(0));
    assert!(call(&registry, &guest, UNMAP, vec![HEAP, 2 * PAGE]).is_err());
    assert_eq!(guest.unmapped.lock().expect("list").len(), 1);
    assert_eq!(available(&registry, &guest), 3 * PAGE);
}
