#![allow(clippy::expect_used)]

mod support;

use std::sync::Mutex;

use support::{fixture_memory, fixture_registry, query};

const EMPTY: &str = "+F7C-hdk7+E";
const FILL: &str = "VkTAsrZDcJ0";
const ADD: &str = "JUimFtKe0Kc";
const DEL: &str = "Nd-u09VFSCA";
const IS: &str = "JnNl8Xr-z4Y";
const PROCMASK: &str = "aPcyptbOiZs";

fn words(memory: &Mutex<Vec<u8>>, offset: usize) -> [u32; 4] {
    let memory = memory.lock().expect("memory");
    let mut out = [0u32; 4];
    for (index, word) in out.iter_mut().enumerate() {
        let at = offset + index * 4;
        *word = u32::from_le_bytes(memory[at..at + 4].try_into().expect("word"));
    }
    out
}

fn call(memory: &std::sync::Arc<Mutex<Vec<u8>>>, nid: &str, args: Vec<u64>) -> u64 {
    let registry = fixture_registry();
    query(&registry, "libkernel", nid, args, memory)
}

#[test]
fn set_operations_follow_the_freebsd_layout() {
    let memory = fixture_memory(0x100);
    assert_eq!(call(&memory, FILL, vec![0x1000]), 0);
    assert_eq!(words(&memory, 0), [u32::MAX; 4]);
    assert_eq!(call(&memory, EMPTY, vec![0x1000]), 0);
    assert_eq!(words(&memory, 0), [0; 4]);
    assert_eq!(call(&memory, ADD, vec![0x1000, 1]), 0);
    assert_eq!(call(&memory, ADD, vec![0x1000, 33]), 0);
    assert_eq!(call(&memory, ADD, vec![0x1000, 128]), 0);
    assert_eq!(words(&memory, 0), [1, 1, 0, 0x8000_0000]);
    assert_eq!(call(&memory, IS, vec![0x1000, 33]), 1);
    assert_eq!(call(&memory, IS, vec![0x1000, 2]), 0);
    assert_eq!(call(&memory, DEL, vec![0x1000, 33]), 0);
    assert_eq!(call(&memory, IS, vec![0x1000, 33]), 0);
}

#[test]
fn invalid_signals_and_null_sets_return_minus_one() {
    let memory = fixture_memory(0x100);
    for (nid, args) in [
        (ADD, vec![0x1000, 0]),
        (ADD, vec![0x1000, 129]),
        (IS, vec![0x1000, 0]),
        (FILL, vec![0]),
        (EMPTY, vec![0]),
    ] {
        assert_eq!(call(&memory, nid, args), u64::MAX, "{nid}");
    }
}

#[test]
fn page_size_and_yields_return_their_modeled_values() {
    let memory = fixture_memory(0x10);
    assert_eq!(call(&memory, "k+AXqu2-eBc", vec![]), 0x4000);
    assert_eq!(call(&memory, "6XG4B33N09g", vec![]), 0);
    assert_eq!(call(&memory, "T72hz6ffq08", vec![]), 0);
    assert_eq!(call(&memory, "crb5j7mkk1c", vec![0x1_4200_1234]), 0);
    // sceKernelIsNeoMode: the runtime models a base PS4.
    assert_eq!(call(&memory, "WslcK1FQcGI", vec![]), 0);
    // A retail console has no general-purpose pins: output bits are accepted, no input is set.
    assert_eq!(call(&memory, "ca7v6Cxulzs", vec![0xff]), 0);
    assert_eq!(call(&memory, "4oXYe9Xmk0Q", vec![]), 0);
    // No sanitizer: no malloc or new replacement table.
    assert_eq!(call(&memory, "py6L8jiVAN8", vec![]), 0);
    assert_eq!(call(&memory, "bnZxYgAFeA0", vec![]), 0);
}

#[test]
fn the_thread_mask_blocks_unblocks_and_reports_the_old_mask() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let q = |args: Vec<u64>| query(&registry, "libkernel", PROCMASK, args, &memory);
    memory.lock().expect("memory")[0..16].copy_from_slice(&[0xff; 16]);
    assert_eq!(q(vec![1, 0x1000, 0x1020]), 0);
    assert_eq!(words(&memory, 0x20), [0; 4]);
    memory.lock().expect("memory")[0..16].copy_from_slice(&[0x0f; 16]);
    assert_eq!(q(vec![2, 0x1000, 0x1020]), 0);
    assert_eq!(words(&memory, 0x20), [u32::MAX; 4]);
    assert_eq!(q(vec![0, 0, 0x1040]), 0);
    assert_eq!(words(&memory, 0x40), [0xf0f0_f0f0; 4]);
    assert_eq!(q(vec![3, 0x1000, 0]), 0);
    assert_eq!(q(vec![0, 0, 0x1040]), 0);
    assert_eq!(words(&memory, 0x40), [0x0f0f_0f0f; 4]);
    assert_eq!(q(vec![9, 0x1000, 0]), 22);
}
