#![allow(clippy::expect_used)]

//! What a stencil plane that a dispatch filled holds (`stencil_fill.rs`): one byte over all of
//! it, stored through a range that covers all of it; anything else is refused by name.

use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

use super::one_byte;

/// Guest memory, from 0 on.
struct Memory(Mutex<Vec<u8>>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let held = self.0.lock().expect("bytes");
        let found = held.get(address as usize..address as usize + bytes.len());
        let outside = || RegistryError::new("test", "memory", "not mapped");
        bytes.copy_from_slice(found.ok_or_else(outside)?);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("a fill is read, never written, by the renderer")
    }
}

const SURFACE: u64 = 0x1_0000;
const PLANE: (u64, u64) = (0x2_0000, 0x1000);

fn memory(value: u8) -> Memory {
    let mut bytes = vec![0; 0x4_0000];
    bytes[PLANE.0 as usize..(PLANE.0 + PLANE.1) as usize].fill(value);
    Memory(Mutex::new(bytes))
}

#[test]
fn a_plane_of_one_byte_stored_over_all_of_it_is_that_byte() {
    for value in [0, 0x2a, 0xff] {
        let held = memory(value);
        assert_eq!(one_byte(SURFACE, PLANE, PLANE, &held).expect("one"), value);
        // A range that covers more than the plane does too.
        let wide = (PLANE.0 - 0x100, PLANE.1 + 0x200);
        assert_eq!(one_byte(SURFACE, PLANE, wide, &held).expect("wider"), value);
    }
}

#[test]
fn a_store_over_part_of_the_plane_or_a_plane_of_two_bytes_is_refused_by_name() {
    let held = memory(7);
    let part = (PLANE.0, PLANE.1 - 1);
    let error = one_byte(SURFACE, PLANE, part, &held).expect_err("part");
    assert!(
        error.to_string().contains("not the whole stencil plane"),
        "{error}"
    );
    let after = (PLANE.0 + 1, PLANE.1);
    assert!(
        one_byte(SURFACE, PLANE, after, &held).is_err(),
        "starts late"
    );
    held.0.lock().expect("bytes")[PLANE.0 as usize + 5] = 9;
    let error = one_byte(SURFACE, PLANE, PLANE, &held).expect_err("two");
    let text = error.to_string();
    assert!(text.contains("holding 0x7 and, at 0x20005, 0x9"), "{text}");
}
