#![allow(clippy::expect_used)]

//! `sceKernelMprotect`: what it hands to the backend, and what it answers by itself.

use std::sync::Mutex;

use os::{Args, Backend, Call, Protections, Registry, RegistryError, Value};

const PROTECT: &str = "vSMAm3cxYTY";
const PAGE: u64 = 0x4000;
const INVALID: u64 = 0x8002_0016;

/// Records what is protected, as a backend does; `refuse` makes it fail.
#[derive(Default)]
struct Guest {
    calls: Mutex<Vec<(u64, u64, u32)>>,
    kept: Protections,
    refuse: bool,
}

struct Query<'a>(&'a Guest, [u64; 3]);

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

    fn protect_memory(&self, start: u64, size: u64, bits: u32) -> Result<(), RegistryError> {
        if self.0.refuse {
            return Err(RegistryError::new("guest memory", "protect", "refused"));
        }
        self.0
            .calls
            .lock()
            .expect("calls")
            .push((start, size, bits));
        self.0.kept.set(start, size, bits)
    }
}

fn protect(guest: &Guest, arguments: [u64; 3]) -> Result<u64, String> {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 1 << 30).expect("startup");
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libkernel",
        nid: PROTECT,
        caller: 0x4000,
        args: &Query(guest, arguments),
    };
    match registry.call(call) {
        Ok(Value::Integer(value)) => Ok(value),
        Ok(Value::Float(value)) => Ok(value.to_bits()),
        Err(error) => Err(error.to_string()),
    }
}

/// The range is widened to 16 KiB pages and the GPU bits reach the backend's record; the two
/// ranges are those of the title's AGC start-up code.
#[test]
fn a_range_is_widened_to_pages_and_keeps_its_gpu_bits() {
    let guest = Guest::default();
    assert_eq!(protect(&guest, [0x13e_c000, 0x4c40, 0x12]), Ok(0));
    assert_eq!(protect(&guest, [0x13f_4000, 0x69b0, 0x11]), Ok(0));
    assert_eq!(protect(&guest, [PAGE + 1, PAGE, 0]), Ok(0));
    let calls = guest.calls.lock().expect("calls").clone();
    let expected = [
        (0x13e_c000, 2 * PAGE, 0x12),
        (0x13f_4000, 2 * PAGE, 0x11),
        (PAGE, 2 * PAGE, 0),
    ];
    assert_eq!(calls, expected);
    let reported = |address| guest.kept.reported(address).expect("reported");
    assert_eq!(reported(0x13f_3fff), Some(0x13));
    assert_eq!(reported(0x13f_4000), Some(0x11));
    assert_eq!(reported(0x13f_c000), None);
}

/// A zero length does nothing, undefined bits are dropped and a range that wraps is EINVAL.
#[test]
fn what_is_answered_without_the_backend() {
    let guest = Guest::default();
    assert_eq!(protect(&guest, [PAGE + 1, 0, 1]), Ok(0));
    assert_eq!(protect(&guest, [PAGE, u64::MAX - PAGE + 1, 1]), Ok(INVALID));
    assert_eq!(protect(&guest, [u64::MAX - 8, 4, 1]), Ok(INVALID));
    assert_eq!(guest.calls.lock().expect("calls").len(), 0);
    assert_eq!(protect(&guest, [PAGE, 1, 0xffff_fff2]), Ok(0));
    let calls = guest.calls.lock().expect("calls").clone();
    assert_eq!(calls, [(PAGE, PAGE, 0x3f2)]);
}

/// A backend that cannot protect the range fails the call; it never answers success.
#[test]
fn a_refused_protection_is_not_a_success() {
    let guest = Guest {
        refuse: true,
        ..Guest::default()
    };
    let error = protect(&guest, [PAGE, PAGE, 0x11]).expect_err("refused");
    assert!(error.contains("protect"), "{error}");
}
