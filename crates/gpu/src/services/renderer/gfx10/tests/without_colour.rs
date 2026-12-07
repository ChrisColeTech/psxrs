#![allow(clippy::expect_used)]

//! A draw that writes no colour leaves its pixel program out when nothing in
//! `DB_SHADER_CONTROL` makes the hardware launch it (`stage.rs`; AnyPS5 `PixelProgramSkipped`),
//! whatever the program's code does. With no device. `llvm-mc -mcpu=gfx1013` assembled the
//! words.

use super::scene::words::*;
use super::scene::{
    PLACED_AT, SIZE, and, build, build_placed, build_placed_over, colored, refused,
};
use crate::constants::gfx10_draw::{CONTEXT_KNOWN, PIXEL_RUNS};
use crate::model::gfx10::surfaces::{DEPTH_BLOCKS, Format, Layout, Rendered, Target};

const DEPTH: u64 = 0x1_8201_0000;
const STENCIL: u64 = 0x1_8301_0000;
const SAVE: u32 = 0xbeea_047e; // s_mov_b64 vcc, exec
const HELPERS: u32 = 0xbefe_0a7e; // s_wqm_b64 exec, exec
const MOVE: u32 = 0x7e00_0200; // v_mov_b32 v0, s0
const COMPARE: u32 = 0x7d84_0080; // v_cmp_eq_u32 vcc, 0, v0
const RESTORE: u32 = 0xbefe_046a; // s_mov_b64 exec, vcc
const SKIP: u32 = 0xbf88_0000; // s_cbranch_execz 0
/// `buffer_store_dword v0, off, s[0:3], 0`.
const STORE: [u32; 2] = [0xe070_0000, 0x8000_0000];
/// `exp mrt0 v0, v0, v0, v0 done compr vm`.
const EXPORT: [u32; 2] = [0xf800_1c0f, 0];
const END: u32 = 0xbf81_0000;

/// A depth clear without colour, its pixel program at `PLACED_AT`, and `more` after it.
fn masked(more: &[u32]) -> Vec<Vec<u32>> {
    let state = [
        pixel(PLACED_AT, 5, 4, &[0]),
        context(0x8e, &[0]),
        context(0x200, &[0x777]),
        clears(0.5, 0),
        depth(DEPTH, STENCIL, SIZE, 0),
        more.to_vec(),
    ];
    and(colored(), state.concat())
}

/// Whether the draw with this program body and these words is refused, and why.
fn outcome(body: &[u32], more: &[u32]) -> Result<(), String> {
    let code = [body, &EXPORT, &[END]].concat();
    let made = build_placed(&masked(more), &program(&code, 5))?;
    let request = made.expect("pixels").request;
    assert!(request.pixel.is_none() && request.colors.is_empty());
    Ok(())
}

/// The lanes it loses, a jump and a store change nothing: the pixel wave never runs. GTA VI's
/// `0f67c104` (`DB_SHADER_CONTROL` 0x10) is such a program, with loops and `s_wqm_b64`.
#[test]
fn any_program_is_left_out_when_nothing_makes_it_run() {
    let bodies = [
        vec![SAVE, HELPERS, MOVE, RESTORE],
        vec![HELPERS, MOVE, COMPARE, RESTORE],
        vec![SAVE, HELPERS, MOVE, SKIP, RESTORE],
        vec![MOVE, STORE[0], STORE[1]],
    ];
    // The orders of the depth test (bits 4 and 5) are no run bits.
    for control in [0, 0x10, 0x20, 0x30] {
        for body in &bodies {
            let result = outcome(body, &context(0x203, &[control]));
            assert_eq!(result, Ok(()), "{control:#x} {body:x?}");
        }
    }
    // A program that isn't there, or isn't found, isn't read.
    assert_eq!(build(&masked(&[])).map(|_| ()), Ok(()));
    // A kept depth export format runs nothing while the control asks for no export.
    assert_eq!(outcome(&bodies[1], &context(0x1c4, &[1])), Ok(()));
}

/// Each bit that makes the hardware launch the program (a kill, an export of depth, stencil or
/// coverage, exec-on-noop) is refused by name.
#[test]
fn a_bit_that_makes_the_program_run_is_refused() {
    let bodies = [vec![MOVE], vec![HELPERS, MOVE, COMPARE, RESTORE]];
    for bit in (0..32).filter(|bit| PIXEL_RUNS & 1 << bit != 0) {
        for body in &bodies {
            let error = outcome(body, &context(0x203, &[0x10 | 1 << bit])).expect_err("runs");
            assert!(error.contains("0x203"), "bit {bit}: {error}");
        }
    }
    // Alpha to coverage isn't among the known registers, so it stops by name before.
    let known = |(first, last): &(usize, usize)| (*first..=*last).contains(&0x2dc);
    assert!(!CONTEXT_KNOWN.iter().any(known));
    refused(&masked(&context(0x2dc, &[1])), &["context register 0x2dc"]);
}

/// A draw with no colour reads `DB_DEPTH_VIEW` as its layers (`colors.rs`): GTA VI's
/// `0x2000000` (`STENCIL_READ_ONLY`, bit 25) names no layer (bits 13+ would read as 4096); a
/// last layer of 1 is refused by name.
#[test]
fn a_read_only_depth_view_is_one_layer_of_a_draw_without_colour() {
    // A stencil test (always, replace) over a surface that was drawn, with this view.
    let with = |view: u32| -> Result<(), String> {
        let code = [&[MOVE, STORE[0], STORE[1]][..], &EXPORT, &[END]].concat();
        let stencil = context(0x10b, &[0x0003_3030, 0x01ff_ff80, 0x01ff_ff80]);
        let more = [context(0x203, &[0x10]), context(0x002, &[view]), stencil].concat();
        let state = [
            pixel(PLACED_AT, 5, 4, &[0]),
            context(0x8e, &[0]),
            depth(DEPTH, STENCIL, SIZE, 0),
            context(0x200, &[0x0070_0771]),
            more,
        ];
        let layout = Layout {
            width: SIZE.0,
            height: SIZE.1,
            swizzle: DEPTH_BLOCKS,
            format: Format::Depth(3),
            htile: 0,
            stencil: STENCIL,
            levels: 1,
            level: 0,
        };
        let mut rendered = Rendered::default();
        rendered.add(Target {
            address: DEPTH,
            layout,
        });
        let packets = and(colored(), state.concat());
        let made = build_placed_over(&packets, &program(&code, 5), &rendered)?;
        assert!(made.expect("pixels").request.colors.is_empty());
        Ok(())
    };
    assert_eq!(with(0x200_0000), Ok(()));
    assert_eq!(with(0x300_0000), Ok(()));
    let error = with(0x2000).expect_err("two layers");
    assert!(error.contains("context register 0x2 is 0x2000"), "{error}");
}

/// A draw that writes colour still runs its program.
#[test]
fn a_draw_with_colour_runs_its_program() {
    let made = build(&colored()).expect("built").expect("pixels");
    assert!(made.request.pixel.is_some() && !made.request.colors.is_empty());
}
