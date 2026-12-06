#![allow(clippy::expect_used)]

//! A new depth surface that a draw reads before any clear of ours (`depth_start.rs`): GTA VI's
//! first draw after the story load, 52 points with a stencil test (compares always, replace,
//! write mask 0x02) and no depth test, on a 256 x 256 surface whose stencil is kept out of its
//! HTILE.

use super::scene::words::*;
use super::scene::{SIZE, and, build_with, colored};

const STENCIL: u64 = 0x1_0000;
/// Right after the stencil plane (64 KiB for `SIZE`), so one block of bytes holds both.
const HTILE: u64 = 0x2_0000;
const DEPTH: u64 = 0x4_0000;
const PLANE: usize = 0x1_0000;
const HTILE_BYTES: usize = 0x8000;

/// The draw over the stencil plane and HTILE words given, with these context words after it.
fn start(stencil: &[u8], word: u32, more: &[Vec<u32>]) -> Result<Option<(f32, u32)>, String> {
    let surface = depth(DEPTH, STENCIL, SIZE, HTILE);
    let control = context(0x200, &[0x0070_0771]);
    let words = context(0x10b, &[0x0003_0030, 0x0102_ffff, 0x0100_00ff]);
    let mut packets = [colored(), vec![surface, control, words]].concat();
    for words in more {
        packets = and(packets, words.clone());
    }
    let mut bytes: Vec<u8> = stencil.iter().copied().cycle().take(PLANE).collect();
    bytes.extend(word.to_le_bytes().iter().cycle().take(HTILE_BYTES));
    let made = build_with(&packets, STENCIL, &bytes)?;
    Ok(made.expect("a draw").request.depth_start)
}

#[test]
fn a_cleared_htile_and_one_stencil_value_start_the_surface() {
    assert_eq!(start(&[0], 0, &[]), Ok(Some((0.0, 0))));
    assert_eq!(start(&[5], 0, &[]), Ok(Some((0.0, 5))));
    // Cleared to 1.0: the register clear depth must say so too.
    let one = context(0xb, &[1f32.to_bits()]);
    assert_eq!(start(&[5], 0xffff_fff0, &[one]), Ok(Some((1.0, 5))));
    let error = start(&[5], 0xffff_fff0, &[]).expect_err("the clear depth is 0");
    assert!(error.contains("cleared to 1"), "{error}");
}

#[test]
fn anything_else_is_refused_by_name() {
    let refused = |stencil: &[u8], word, more: &[Vec<u32>], part: &str| {
        let error = start(stencil, word, more).expect_err("refused");
        assert!(error.contains("nothing was drawn there"), "{error}");
        assert!(error.contains(part), "{part}: {error}");
    };
    refused(&[0, 1], 0, &[], "stencil plane at 0x10000");
    refused(&[0], 0xf, &[], "not a cleared tile");
    // Stencil kept in the HTILE (`DB_STENCIL_INFO` bit 29 clear): any test on it is refused
    // before (`depth.rs`).
    let inside = start(&[0], 0, &[context(0x11, &[0x181])]).expect_err("refused");
    assert!(inside.contains("keeps stencil in its HTILE"), "{inside}");
}

/// Without HTILE, nothing says what the surface held.
#[test]
fn a_surface_without_htile_is_refused() {
    let surface = depth(DEPTH, STENCIL, SIZE, 0);
    let control = context(0x200, &[0x0070_0771]);
    let packets = [colored(), vec![surface, control]].concat();
    let error = build_with(&packets, STENCIL, &[0; PLANE]).err();
    let error = error.expect("refused");
    assert!(error.contains("it has no HTILE"), "{error}");
}
