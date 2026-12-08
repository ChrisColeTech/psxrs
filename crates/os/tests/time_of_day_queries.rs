#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
#[cfg(windows)]
use std::time::{SystemTime, UNIX_EPOCH};

use os::{Args, Backend, Call, Registry, RegistryError, Value};
#[cfg(windows)]
use support::query;
use support::{fixture_memory, fixture_registry, vec_memory};

const POSIX: &str = "libScePosix";
const KERNEL: &str = "libkernel";

/// Guest memory at 0x1000 with the thread pointer there (errno at 0x1030).
struct ThreadArgs {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for ThreadArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.memory, address, output)
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.memory, address, input)
    }

    fn thread_pointer(&self) -> Option<u64> {
        Some(0x1000)
    }
}

fn call(
    registry: &Registry,
    memory: &Arc<Mutex<Vec<u8>>>,
    library: &str,
    nid: &str,
    a: &[u64],
) -> u64 {
    let args = ThreadArgs {
        integers: a.to_vec(),
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module: library,
        nid,
        caller: 0x4000,
        args: &args,
    };
    let Value::Integer(value) = registry.call(call).expect("time call") else {
        unreachable!("time calls return integers");
    };
    value
}

fn word(memory: &Arc<Mutex<Vec<u8>>>, offset: usize, size: usize) -> Vec<u8> {
    memory.lock().expect("m")[offset..offset + size].to_vec()
}

fn errno(memory: &Arc<Mutex<Vec<u8>>>) -> u32 {
    u32::from_le_bytes(word(memory, 0x30, 4).try_into().expect("errno"))
}

/// `gettimeofday` (Neptunia x Senran Kagura's stop, both libraries) writes the host time as
/// seconds and microseconds and the host zone as minutes west and a DST flag; the `sce` forms
/// write the same zone; a null output is skipped; an unwritable one is EFAULT.
// Windows-only until M2: the macOS host-service arm (docs/13 §4.1).
#[cfg(windows)]
#[test]
fn gettimeofday_writes_the_host_time_and_zone() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x80);
    let before = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("now")
        .as_secs();
    for library in [KERNEL, POSIX] {
        assert_eq!(
            call(
                &registry,
                &memory,
                library,
                "n88vx3C5nW8",
                &[0x1040, 0x1050]
            ),
            0
        );
        let seconds = u64::from_le_bytes(word(&memory, 0x40, 8).try_into().expect("s"));
        let micros = u64::from_le_bytes(word(&memory, 0x48, 8).try_into().expect("us"));
        assert!(
            seconds >= before && seconds <= before + 5,
            "{seconds} vs {before}"
        );
        assert!(micros < 1_000_000);
    }
    let zone = word(&memory, 0x50, 8);
    let west = i32::from_le_bytes(zone[..4].try_into().expect("west"));
    let daylight = i32::from_le_bytes(zone[4..].try_into().expect("dst"));
    assert!((-14 * 60..=12 * 60).contains(&west), "{west}");
    assert!(daylight == 0 || daylight == 1);
    memory.lock().expect("m")[0x58..0x60].fill(0xff);
    assert_eq!(
        query(&registry, KERNEL, "kOcnerypnQA", vec![0x1058], &memory),
        0
    );
    assert_eq!(word(&memory, 0x58, 8), zone);
    assert_eq!(
        call(&registry, &memory, KERNEL, "ejekcaNQNq0", &[0x1060]),
        0
    );
    assert!(u64::from_le_bytes(word(&memory, 0x60, 8).try_into().expect("s")) >= before);
    assert_eq!(call(&registry, &memory, KERNEL, "n88vx3C5nW8", &[0, 0]), 0);
    assert_eq!(
        call(&registry, &memory, KERNEL, "n88vx3C5nW8", &[0x9000, 0]),
        u64::MAX
    );
    assert_eq!(errno(&memory), 14);
    assert_eq!(
        call(&registry, &memory, KERNEL, "ejekcaNQNq0", &[0x9000]),
        0x8002_000e
    );
}

/// `nanosleep` blocks for the request and zeroes the remainder; a null request or nanoseconds
/// outside `[0, 1e9)` is EINVAL (-1 with errno, or `0x80020016` from `sceKernelNanosleep`).
#[test]
fn nanosleep_sleeps_and_checks_the_request() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x80);
    {
        let mut bytes = memory.lock().expect("m");
        bytes[0x40..0x48].copy_from_slice(&0u64.to_le_bytes());
        bytes[0x48..0x50].copy_from_slice(&3_000_000u64.to_le_bytes());
        bytes[0x50..0x60].fill(0xff);
    }
    for library in [KERNEL, POSIX] {
        let start = Instant::now();
        assert_eq!(
            call(
                &registry,
                &memory,
                library,
                "yS8U2TGCe1A",
                &[0x1040, 0x1050]
            ),
            0
        );
        assert!(start.elapsed() >= Duration::from_millis(3));
        assert_eq!(word(&memory, 0x50, 16), vec![0; 16]);
    }
    assert_eq!(
        call(&registry, &memory, KERNEL, "QvsZxomvUHs", &[0x1040, 0]),
        0
    );
    assert_eq!(
        call(&registry, &memory, POSIX, "yS8U2TGCe1A", &[0, 0]),
        u64::MAX
    );
    assert_eq!(errno(&memory), 22);
    memory.lock().expect("m")[0x48..0x50].copy_from_slice(&1_000_000_000u64.to_le_bytes());
    assert_eq!(
        call(&registry, &memory, KERNEL, "QvsZxomvUHs", &[0x1040, 0]),
        0x8002_0016
    );
    memory.lock().expect("m")[0x48..0x50].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(
        call(&registry, &memory, KERNEL, "yS8U2TGCe1A", &[0x1040, 0]),
        u64::MAX
    );
    let start = Instant::now();
    assert_eq!(call(&registry, &memory, POSIX, "QcteRwbsnV0", &[2_000]), 0);
    assert_eq!(call(&registry, &memory, KERNEL, "1jfXLRVzisc", &[2_000]), 0);
    assert!(start.elapsed() >= Duration::from_millis(4));
}
