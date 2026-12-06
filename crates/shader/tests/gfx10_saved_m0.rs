//! A copy of a register nothing wrote (`translate/copies.rs`): GTA VI's programs save M0 and
//! restore it around their own use, which translates; a real read of the copy, or of M0 after
//! the restore, is refused as a read of the unwritten M0 is. `llvm-mc -mcpu=gfx1013` assembled
//! the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::pixel::exporting;
use shader::{Error, compile};

/// `s_mov_b32 s6, m0`, `s_movk_i32 m0, 0x10`, `s_mov_b32 m0, s6`.
const SAVED: [u32; 3] = [0xbe86_037c, 0xb07c_0010, 0xbefc_0306];
/// `v_mov_b32 v0, 1.0`.
const EXPORTED: u32 = 0x7e00_02f2;

#[test]
fn m0_saved_and_restored_translates() {
    let compiled = compile(&exporting(&[&SAVED[..], &[EXPORTED]].concat()));
    compiled.unwrap_or_else(|error| panic!("{error}"));
}

#[test]
fn a_read_of_the_copy_or_of_m0_after_it_is_refused() {
    // v_mov_b32 v0, s6; v_mov_b32 v0, m0.
    for read in [0x7e00_0206, 0x7e00_027c] {
        let result = compile(&exporting(&[&SAVED[..], &[read]].concat()));
        let Err(Error::Decode { reason, .. }) = result else {
            panic!("an unwritten copy was read");
        };
        assert!(reason.contains("which nothing has written"), "{reason}");
    }
}
