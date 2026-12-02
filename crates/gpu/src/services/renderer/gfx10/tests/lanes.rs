#![allow(clippy::expect_used)]

//! Which pixel programs that write EXEC are left out of a draw without colour, with no device.
//! `llvm-mc -mcpu=gfx1013` assembled the words.

use super::scene::words::*;
use super::scene::{PLACED_AT, SIZE, and, build, build_placed, colored, rectangle, refused};
use crate::constants::gfx10_draw::CONTEXT_KNOWN;

const DEPTH: u64 = 0x1_8201_0000;
const STENCIL: u64 = 0x1_8301_0000;
const SAVE: u32 = 0xbeea_047e; // s_mov_b64 vcc, exec
const HELPERS: u32 = 0xbefe_0a7e; // s_wqm_b64 exec, exec
const MOVE: u32 = 0x7e00_0200; // v_mov_b32 v0, s0
const COMPARE: u32 = 0x7d84_0080; // v_cmp_eq_u32 vcc, 0, v0
const RESTORE: u32 = 0xbefe_046a; // s_mov_b64 exec, vcc
/// `exp mrt0 v0, v0, v0, v0 done compr vm`, and without the valid mask.
const EXPORT: [u32; 2] = [0xf800_1c0f, 0];
const UNMASKED: [u32; 2] = [0xf800_0c0f, 0];
const END: u32 = 0xbf81_0000;

/// A depth clear without colour, with a program that has its registers.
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

/// Why the draw is refused with this program, or that it isn't.
fn reason(body: &[u32], export: [u32; 2], more: &[u32]) -> String {
    let code = [body, &export, &[END]].concat();
    match build_placed(&masked(more), &program(&code, 5)) {
        Err(reason) => reason,
        Ok(made) => {
            let request = made.expect("pixels").request;
            assert!(request.pixel.is_none() && request.color.is_none());
            "left out".to_owned()
        }
    }
}

/// The title program's shape. The lanes it puts back are the ones it had, and the program that
/// can put back others is refused: a comparison of data, before the helper lanes or after.
#[test]
fn only_a_program_that_keeps_every_lane_is_left_out() {
    let kept = [SAVE, HELPERS, MOVE, RESTORE];
    assert_eq!(reason(&kept, EXPORT, &[]), "left out");
    // Saved again after it was put back.
    let twice = [SAVE, HELPERS, RESTORE, SAVE, HELPERS, MOVE, RESTORE];
    assert_eq!(reason(&twice, EXPORT, &[]), "left out");
    for lost in [
        &[HELPERS, MOVE, COMPARE, RESTORE][..],
        &[SAVE, HELPERS, MOVE, COMPARE, RESTORE],
        &[SAVE, MOVE, COMPARE, HELPERS, RESTORE],
        &[MOVE, COMPARE, HELPERS, RESTORE],
    ] {
        let reason = reason(lost, EXPORT, &[]);
        assert!(reason.contains("a write of EXEC that doesn't"), "{reason}");
    }
}

/// Its lanes can be followed, but it also stores to memory. A pixel program's store has no
/// translation now. If it gets one, the program has another effect, and is still refused.
#[test]
fn a_program_that_keeps_its_lanes_and_stores_is_refused() {
    // buffer_store_dword v0, off, s[0:3], 0
    let stores = [SAVE, HELPERS, MOVE, RESTORE, 0xe070_0000, 0x8000_0000];
    let buffer = [0x1000, 4 << 16, 16, 0x0001_4fac];
    let reason = reason(&stores, EXPORT, &pixel(PLACED_AT, 5, 4, &buffer));
    assert!(reason.contains("can't rule that out"), "{reason}");
}

/// Helper lanes could still be on, or the saved lanes could have changed, also by half or by
/// a load.
#[test]
fn helper_lanes_at_the_export_or_in_the_saved_mask_are_refused() {
    let on = "an export with helper lanes on";
    let not_kept = "a write of EXEC that doesn't keep or put back its saved lanes";
    let low = 0xbeea_0380; // s_mov_b32 vcc_lo, 0
    let high = 0xbeeb_0380; // s_mov_b32 vcc_hi, 0
    let wide = [0xf404_1a80, 0xfa00_0000]; // s_load_dwordx2 vcc, s[0:1], null
    let half = 0xbefe_036a; // s_mov_b32 exec_lo, vcc_lo
    for (body, named) in [
        (vec![SAVE, HELPERS, MOVE], on),
        // Saved with the helper lanes on.
        (vec![SAVE, HELPERS, SAVE, RESTORE], not_kept),
        (vec![HELPERS, SAVE, RESTORE], not_kept),
        (vec![SAVE, HELPERS, low, RESTORE], not_kept),
        (vec![SAVE, HELPERS, high, RESTORE], not_kept),
        (vec![SAVE, HELPERS, wide[0], wide[1], RESTORE], not_kept),
        (vec![SAVE, HELPERS, half], not_kept),
    ] {
        let reason = reason(&body, EXPORT, &[]);
        assert!(reason.contains(named), "{body:x?}: {reason}");
    }
}

/// What a translation isn't asked about, in a program that keeps its lanes otherwise.
#[test]
fn a_program_whose_lanes_cannot_be_followed_is_refused() {
    let kept = [SAVE, HELPERS, MOVE, RESTORE];
    let first_lane = 0x7e02_0500; // v_readfirstlane_b32 s1, v0
    let skip = 0xbf88_0000; // s_cbranch_execz 0
    let with = |word: u32| [&kept[..3], &[word], &kept[3..]].concat();
    for (body, export, named) in [
        (kept.to_vec(), UNMASKED, "an export without the valid mask"),
        (kept.to_vec(), [0xbf80_0000; 2], "no export"),
        (with(first_lane), EXPORT, "v_readfirstlane_b32"),
        (with(skip), EXPORT, "a jump: s_cbranch_execz"),
    ] {
        let reason = reason(&body, export, &[]);
        for part in ["its translation can't rule that out", named] {
            assert!(reason.contains(part), "{part}: {reason}");
        }
    }
}

/// Every register that could let such a program change depth, coverage or a count. With any
/// other order of the depth test, the program isn't left out either.
#[test]
fn every_other_state_of_such_a_program_is_refused() {
    let kept = [SAVE, HELPERS, MOVE, RESTORE];
    for bit in (0..32).filter(|bit| *bit != 4) {
        let reason = reason(&kept, EXPORT, &context(0x203, &[0x10 | 1 << bit]));
        assert!(reason.contains("0x203"), "bit {bit}: {reason}");
    }
    for order in [0, 0x20] {
        let reason = reason(&kept, EXPORT, &context(0x203, &[order]));
        assert!(reason.contains("0x203"), "{order:#x}: {reason}");
    }
    let formats = reason(&kept, EXPORT, &context(0x1c4, &[1]));
    assert!(formats.contains("a depth export"), "{formats}");
    // Alpha to coverage, and the sample counter's control.
    for register in [0x2dc, 0x001] {
        let known = |(first, last): &(usize, usize)| (*first..=*last).contains(&register);
        assert!(!CONTEXT_KNOWN.iter().any(known), "{register:#x}");
        let reason = reason(&kept, EXPORT, &context(register as u32, &[0x1234]));
        let named = format!("context register {register:#x} set to 0x1234");
        assert!(reason.contains(&named), "{reason}");
    }
    let unsettled = vec![
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        shader(8, &[(PLACED_AT >> 8) as u32, 0]),
        shader(6, &[5]),
        no_color(),
        context(0x203, &[0x10]),
        depth(DEPTH, STENCIL, SIZE, 0),
        clears(0.5, 0),
        context(0x200, &[0x777]),
    ];
    let code = program(&[&kept[..], &EXPORT, &[END]].concat(), 5);
    let error = build_placed(&unsettled, &code).err().expect("unsettled");
    assert!(error.contains("can't rule that out"), "{error}");
    assert!(error.contains("not settled"), "{error}");
    // The quick check needs none of this for a program that leaves its lanes alone.
    refused(&masked(&[]), &["no footer"]);
    assert!(build(&colored()).is_ok());
}

/// The title's own program `449c9551`, read when the test runs, and never drawn. Opt-in:
/// `PSXRS_GFX10_TITLE=<extracted title folder>`.
#[test]
fn the_titles_sprite_program_is_left_out() {
    const CHECKSUM: u32 = 0x449c_9551;
    let Some(folder) = std::env::var_os("PSXRS_GFX10_TITLE") else {
        println!("skipped: set PSXRS_GFX10_TITLE");
        return;
    };
    let mut folders = vec![std::path::PathBuf::from(folder)];
    let mut found = None;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.ends_with("sprite.shader") {
                found = Some(path);
            }
        }
    }
    let file = std::fs::read(found.expect("sprite.shader")).expect("its bytes");
    let word = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("four"));
    let footers = (0..file.len() - 48).filter(|at| file[*at..].starts_with(b"barefoot"));
    let footer = footers.into_iter().find(|at| word(at + 8) == CHECKSUM);
    let footer = footer.expect("the program's footer");
    let length = word(footer + 20) as usize;
    let blocks = (0..footer)
        .rev()
        .filter(|at| file[*at..].starts_with(b"sl00"));
    let debug = blocks.into_iter().next().expect("the debug block");
    let start = debug - length.next_multiple_of(16);
    let words: Vec<u32> = (start..start + length).step_by(4).map(word).collect();
    // A made-up 2D texture and sampler. The program is translated for their kinds.
    let texture = [1, 56 << 20, 0, 0x9000_0fac, 0, 0, 0, 0];
    let user = [&texture[..], &[0x92, 0x00ff_f000, 0x0950_0000, 0]].concat();
    let state = pixel(PLACED_AT, CHECKSUM, 4, &user);
    let made = build_placed(&masked(&state), &program(&words, CHECKSUM));
    let request = made.expect("a request").expect("pixels").request;
    assert!(request.pixel.is_none() && request.color.is_none());
    println!("{CHECKSUM:08x}, {length} bytes: left out of a draw without colour");
}
