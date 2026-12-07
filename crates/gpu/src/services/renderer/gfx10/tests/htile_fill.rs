#![allow(clippy::expect_used)]

//! Which ranges are a drawn depth surface's HTILE that a dispatch may rewrite (`htile_fill.rs`),
//! and that one it rewrote as cleared counts as cleared in full for the tests that follow.

use super::{Cleared, cleared_in_full, htile_of, wrote};
use crate::model::gfx10::surfaces::{DEPTH_BLOCKS, Format, Layout, Rendered, Target};
use os::{GuestAccess, RegistryError};
use std::sync::Mutex;

/// Guest memory, from 0 on, that a test may change as the CPU would.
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
        unreachable!("HTILE is never written")
    }
}

const DEPTH: u64 = 0xfb_c2da_0000;
const HTILE: u64 = 0xfb_c41a_0000;

/// GTA VI's 2048 x 2048 surface (m4): its HTILE is 0x40000 bytes.
fn surface(format: Format) -> Target {
    Target {
        address: DEPTH,
        layout: Layout {
            width: 2048,
            height: 2048,
            swizzle: DEPTH_BLOCKS,
            format,
            htile: HTILE,
            stencil: 0xfb_c3da_0000,
            levels: 1,
            level: 0,
        },
    }
}

/// Inside the HTILE of a surface whose depth no draw wrote, and nothing else.
#[test]
fn only_the_htile_of_a_surface_whose_depth_was_not_written_is_opened() {
    let mut rendered = Rendered::default();
    rendered.add(surface(Format::Depth(3)));
    let found = htile_of(&rendered, HTILE, 0x4_0000).expect("its HTILE");
    assert_eq!(found.address, DEPTH);
    assert!(
        htile_of(&rendered, HTILE + 0x1000, 0x10).is_some(),
        "a part"
    );
    assert!(htile_of(&rendered, HTILE, 0x4_0001).is_none(), "past it");
    assert!(
        htile_of(&rendered, DEPTH, 0x10).is_none(),
        "the depth plane"
    );
    // A colour target's DCC keys are `dcc_fill`'s.
    let mut colour = Rendered::default();
    let format = Format::Color {
        data: 10,
        number: 0,
        order: 0,
    };
    colour.add(surface(format));
    assert!(htile_of(&colour, HTILE, 0x10).is_none(), "keys");
    // Once a draw wrote its depth, its HTILE in memory isn't the console's.
    wrote(&mut rendered, DEPTH);
    wrote(&mut rendered, DEPTH);
    assert_eq!(rendered.depth_written, vec![DEPTH]);
    assert!(htile_of(&rendered, HTILE, 0x4_0000).is_none(), "written");
}

/// GTA VI's draws test depth on the surface its dispatch `62f2c13c` cleared through HTILE (run
/// p26diag): the rewrite is a full clear of that surface, valid until the CPU could act or the
/// HTILE changes.
#[test]
fn an_htile_rewritten_as_cleared_answers_the_depth_tests_that_follow() {
    let target = Target {
        address: 0x1_0000,
        layout: Layout {
            width: 128,
            height: 64,
            swizzle: DEPTH_BLOCKS,
            format: Format::Depth(3),
            htile: 0x3_0000,
            stencil: 0x2_0000,
            levels: 1,
            level: 0,
        },
    };
    let memory = Memory(Mutex::new(vec![0; 0x4_0000]));
    let mut cleared = Cleared::default();
    let refusal = |cleared: &Cleared, point| {
        let error = cleared.check(&target, point, &memory).expect_err("refused");
        error.to_string()
    };
    assert!(refusal(&cleared, 7).contains("no draw has cleared in full"));
    cleared_in_full(&mut cleared, &target, 7, &memory);
    assert!(cleared.check(&target, 7, &memory).is_ok());
    assert!(refusal(&cleared, 8).contains("a submit, write, release, wait or flip"));
    memory.0.lock().expect("bytes")[0x3_0010] = 0x10;
    assert!(refusal(&cleared, 7).contains("something wrote after its last full clear"));
}
