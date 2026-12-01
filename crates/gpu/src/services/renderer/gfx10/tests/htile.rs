#![allow(clippy::expect_used)]

//! When a depth test on a surface with HTILE is refused, over plain memory. There is no
//! device (`tests/gfx10_htile.rs` draws). The memory can't be written through the guest's
//! access at all, so anything here that tried to would fail.

use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

use super::{Cleared, read};
use crate::model::gfx10::surfaces::{DEPTH_BLOCKS, Format, Layout, Target};

const HTILE: u64 = 0x3_0000;
/// For any surface of up to 1024 x 512.
const HTILE_BYTES: usize = 0x8000;
const END: usize = 0x3_8000;
/// The last point before the clears and tests here where the CPU could act.
const POINT: u64 = 7;

fn target(htile: u64) -> Target {
    Target {
        address: 0x1_0000,
        layout: Layout {
            width: 128,
            height: 64,
            swizzle: DEPTH_BLOCKS,
            format: Format::Depth(3),
            htile,
            stencil: 0x2_0000,
        },
    }
}

/// Memory from 0 to `END`.
struct Memory(Mutex<Vec<u8>>);

impl Memory {
    fn new() -> Self {
        Self(Mutex::new((0..END).map(|at| (at / 7) as u8).collect()))
    }

    /// A write from the CPU.
    fn put(&self, address: u64, byte: u8) {
        self.0.lock().expect("bytes")[address as usize] = byte;
    }

    fn all(&self) -> Vec<u8> {
        self.0.lock().expect("bytes").clone()
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let held = self.0.lock().expect("bytes");
        let found = held.get(address as usize..address as usize + bytes.len());
        let outside = || RegistryError::new("test", "memory", "not mapped");
        bytes.copy_from_slice(found.ok_or_else(outside)?);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("HTILE is never written")
    }
}

/// A full clear of `target` with nothing written during it.
fn clear(cleared: &mut Cleared, target: &Target, memory: &Memory) {
    cleared.add(target, POINT, read(target, memory), read(target, memory));
}

fn refused(cleared: &Cleared, target: &Target, memory: &Memory, parts: &[&str]) {
    let error = cleared.check(target, POINT, memory).expect_err("refused");
    let error = error.to_string();
    for part in ["with HTILE at 0x3"].iter().chain(parts) {
        assert!(error.contains(part), "{part}: {error}");
    }
}

#[test]
fn only_a_surface_that_was_cleared_in_full_may_be_tested() {
    let (memory, mut cleared) = (Memory::new(), Cleared::default());
    let target = target(HTILE);
    refused(&cleared, &target, &memory, &["no draw has cleared in full"]);
    clear(&mut cleared, &target, &memory);
    let before = memory.all();
    assert!(cleared.check(&target, POINT, &memory).is_ok());
    assert_eq!(memory.all(), before, "nothing is written");
}

/// What HTILE says is never used: zeros, which would say that everything is cleared, allow
/// nothing, and after a clear any change stops, also one to zeros.
#[test]
fn what_htile_says_never_counts_as_a_clear() {
    let (memory, mut cleared) = (Memory::new(), Cleared::default());
    let target = target(HTILE);
    (HTILE..END as u64).for_each(|at| memory.put(at, 0));
    refused(&cleared, &target, &memory, &["no draw has cleared in full"]);
    (HTILE..END as u64).for_each(|at| memory.put(at, 0xff));
    clear(&mut cleared, &target, &memory);
    (HTILE..END as u64).for_each(|at| memory.put(at, 0));
    refused(
        &cleared,
        &target,
        &memory,
        &["0x30000", "was 0xff and is 0x00"],
    );
}

/// One byte, at either end of the range and inside it. A byte outside it isn't HTILE's.
#[test]
fn a_changed_byte_is_found_with_its_address() {
    let target = target(HTILE);
    for address in [HTILE, HTILE + 0x1234, END as u64 - 1] {
        let (memory, mut cleared) = (Memory::new(), Cleared::default());
        clear(&mut cleared, &target, &memory);
        let byte = !memory.all()[address as usize];
        memory.put(address, byte);
        let now = format!("is {byte:#04x}");
        let place = format!("the byte at {address:#x}");
        refused(&cleared, &target, &memory, &["wrote after", &place, &now]);
        // A new full clear starts again.
        clear(&mut cleared, &target, &memory);
        assert!(cleared.check(&target, POINT, &memory).is_ok());
    }
    let (memory, mut cleared) = (Memory::new(), Cleared::default());
    clear(&mut cleared, &target, &memory);
    memory.put(HTILE - 1, 0x99);
    assert!(cleared.check(&target, POINT, &memory).is_ok());
}

/// Any later point ends it, with HTILE as it was. A full clear after the point starts again.
#[test]
fn a_point_after_the_clear_refuses_a_test_with_unchanged_htile() {
    let (memory, mut cleared) = (Memory::new(), Cleared::default());
    let target = target(HTILE);
    clear(&mut cleared, &target, &memory);
    for (point, count) in [(POINT + 1, "1 of them"), (POINT + 40, "40 of them")] {
        let error = cleared.check(&target, point, &memory).expect_err("later");
        let error = error.to_string();
        for part in ["could have let the CPU clear it again", count] {
            assert!(error.contains(part), "{part}: {error}");
        }
    }
    let held = read(&target, &memory);
    cleared.add(&target, POINT + 1, held.clone(), held);
    assert!(cleared.check(&target, POINT + 1, &memory).is_ok());
    assert!(cleared.check(&target, POINT + 2, &memory).is_err());
}

/// The gap that is left open: without a point in between, a CPU write of the same bytes looks
/// like no write.
#[test]
fn a_write_of_the_same_bytes_is_not_found() {
    let (memory, mut cleared) = (Memory::new(), Cleared::default());
    let target = target(HTILE);
    clear(&mut cleared, &target, &memory);
    let held = memory.all();
    (HTILE..END as u64).for_each(|at| memory.put(at, held[at as usize]));
    assert!(cleared.check(&target, POINT, &memory).is_ok());
}

/// Depths below 0 may be tested only while the surface holds nothing but its last full clear.
#[test]
fn only_a_full_clear_with_no_depth_drawn_since_allows_depths_below_0() {
    let (memory, mut cleared) = (Memory::new(), Cleared::default());
    let target = target(HTILE);
    cleared.writes(&target);
    assert!(cleared.check_depths(&target).is_err(), "no clear");
    for _ in 0..2 {
        clear(&mut cleared, &target, &memory);
        assert!(cleared.check_depths(&target).is_ok());
        cleared.writes(&target);
        let error = cleared.check_depths(&target).expect_err("drawn");
        assert!(error.to_string().contains("0x10000"), "{error}");
        // A test of depths from 0 to 1 still may.
        assert!(cleared.check(&target, POINT, &memory).is_ok());
    }
}

#[test]
fn a_clear_whose_htile_changed_or_cannot_be_read_allows_no_test() {
    let (memory, mut cleared) = (Memory::new(), Cleared::default());
    let whole = target(HTILE);
    let before = read(&whole, &memory);
    memory.put(HTILE + 5, !memory.all()[HTILE as usize + 5]);
    cleared.add(&whole, POINT, before, read(&whole, &memory));
    refused(&cleared, &whole, &memory, &["changed during the clear"]);
    // Its last byte isn't mapped.
    let past = target(HTILE + 0x100);
    assert_eq!(past.htile(), Some((HTILE + 0x100, HTILE_BYTES as u64)));
    clear(&mut cleared, &past, &memory);
    refused(&cleared, &past, &memory, &["isn't known", "not mapped"]);
    // Mapped at the clear, and not at the test.
    clear(&mut cleared, &whole, &memory);
    memory.0.lock().expect("bytes").truncate(END - 1);
    refused(&cleared, &whole, &memory, &["can't be read", "not mapped"]);
}
