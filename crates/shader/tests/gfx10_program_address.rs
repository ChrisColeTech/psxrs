//! `s_getpc_b64` (`translate/copies.rs`): the program's own address isn't known when it is
//! translated, so the pair, and an add of it, hold that reason instead of a value; a program
//! that never reads them compiles, and a read is refused by the reason. `llvm-mc
//! -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::exporting;
use shader::{Error, compile};

/// s_getpc_b64 s[0:1]; s_add_u32 s0, 0x107c, s0; s_addc_u32 s1, 0, s1: the address of data
/// 0x107c bytes on, as GTA VI's compiler takes it.
const ADDRESS: [u32; 4] = [0xbe80_1f00, 0x8000_00ff, 0x0000_107c, 0x8201_0180];
/// v_mov_b32 v0, 0, then v_mov_b32 v0, s0.
const UNREAD: u32 = 0x7e00_0280;
const READ: u32 = 0x7e00_0200;

#[test]
fn an_address_nothing_reads_compiles() {
    let body = [&ADDRESS[..], &[UNREAD]].concat();
    let compiled = compile(&exporting(&body)).unwrap_or_else(|error| panic!("{error}"));
    if let Some(Err(message)) = support::validate(&compiled.spirv) {
        panic!("spirv-val: {message}");
    }
}

#[test]
fn a_read_of_the_address_is_refused_by_its_reason() {
    for body in [&[&ADDRESS[..], &[READ]].concat(), &[ADDRESS[0], READ][..]] {
        let Err(Error::Decode { reason, .. }) = compile(&exporting(body)) else {
            panic!("compiled");
        };
        assert!(reason.contains("the program's own address"), "{reason}");
    }
}
