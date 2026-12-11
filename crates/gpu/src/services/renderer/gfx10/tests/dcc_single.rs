#![allow(clippy::expect_used)]

//! A target whose DCC keys say "single" (0x10) reads as the first texel of its 256-byte
//! blocks, when they are all one (`dcc_single.rs`).

use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

use super::colour_of;
use crate::model::gfx10::surfaces::{Format, Layout, Target};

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
        unreachable!("a colour is read, never written")
    }
}

const AT: u64 = 0x1_0000;

fn target(data: u32, order: u32) -> Target {
    let format = Format::Color {
        data,
        number: 0,
        order,
    };
    let layout = Layout {
        width: 128,
        height: 64,
        swizzle: 27,
        format,
        htile: 0x80_0000,
        stencil: 0,
        levels: 1,
        level: 0,
    };
    Target {
        address: AT,
        layout,
    }
}

/// Memory with each 256-byte block of the target's texels starting with `first`, and the rest
/// of the block holding other bytes.
fn memory(target: &Target, first: &[u8]) -> Memory {
    let (at, bytes) = target.level_texels();
    let mut held = vec![0x77; (at + bytes) as usize];
    for block in (at as usize..(at + bytes) as usize).step_by(256) {
        held[block..block + first.len()].copy_from_slice(first);
    }
    Memory(Mutex::new(held))
}

#[test]
fn blocks_that_all_start_with_one_texel_are_that_colour_in_each_format() {
    // 8_8_8_8, red first: red 255, green 0, blue 0, alpha 255 stored r, g, b, a.
    let target8 = target(10, 0);
    let held = memory(&target8, &[255, 0, 0, 255]);
    assert_eq!(
        colour_of(&target8, &held).expect("one"),
        [1.0, 0.0, 0.0, 1.0]
    );
    // Blue first swaps the first and third.
    let bgra = target(10, 1);
    let held = memory(&bgra, &[255, 0, 0, 255]);
    assert_eq!(colour_of(&bgra, &held).expect("one"), [0.0, 0.0, 1.0, 1.0]);
    // 16_16 float: red 1.0 (0x3c00), green 2.0 (0x4000).
    let halves = target(5, 0);
    let held = memory(&halves, &[0x00, 0x3c, 0x00, 0x40]);
    assert_eq!(
        colour_of(&halves, &held).expect("one"),
        [1.0, 2.0, 0.0, 1.0]
    );
    // 32_32 float: red 0.5, green 0.25.
    let words = target(11, 0);
    let first = [0.5f32.to_le_bytes(), 0.25f32.to_le_bytes()].concat();
    let held = memory(&words, &first);
    assert_eq!(
        colour_of(&words, &held).expect("one"),
        [0.5, 0.25, 0.0, 1.0]
    );
}

#[test]
fn blocks_that_start_differently_or_a_format_without_a_decoding_are_refused_by_name() {
    let target8 = target(10, 0);
    let held = memory(&target8, &[255, 0, 0, 255]);
    let (at, _) = target8.level_texels();
    held.0.lock().expect("bytes")[at as usize + 3 * 256] = 9;
    let error = colour_of(&target8, &held).expect_err("block 3 differs");
    let text = error.to_string();
    assert!(text.contains("in block 3, [09, 00, 00, ff]"), "{text}");
    let other = target(14, 0);
    let held = memory(&other, &[1; 16]);
    let error = colour_of(&other, &held).expect_err("no decoding");
    assert!(error.to_string().contains("data format 14"), "{error}");
}
