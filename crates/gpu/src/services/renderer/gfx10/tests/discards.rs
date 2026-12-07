#![allow(clippy::expect_used)]

//! A pixel program that discards (`stage.rs`, "A program that discards"): GTA VI's draw at
//! 420.7 s (o1) binds one with `DB_SHADER_CONTROL` 0x10, early tests and no `KILL_ENABLE`. A
//! colour draw is drawn with the device's discard whatever the register says; a draw that also
//! writes depth or stencil is refused only when the DB tests before the program.

use super::scene::words::*;
use super::scene::{KILLING_AT, SIZE, and, build, build_over, colored, refused};
use crate::model::gfx10::surfaces::{DEPTH_BLOCKS, Format, Layout, Rendered, Target};

const DEPTH: u64 = 0x1_8201_0000;
const STENCIL: u64 = 0x1_8301_0000;

/// A colour draw whose pixel program turns lanes off before its export, with this control.
fn killing(control: u32) -> Vec<Vec<u32>> {
    let program = pixel(KILLING_AT, 3, 4, &[0; 4]);
    and(and(colored(), program), context(0x203, &[control]))
}

/// The same, with GTA VI's stencil test (compares always, replace) on a drawn surface.
fn stenciled(control: u32) -> Result<Option<super::Made>, String> {
    let words = context(0x10b, &[0x0003_3030, 0x01ff_ff80, 0x01ff_ff80]);
    let surface = depth(DEPTH, STENCIL, SIZE, 0);
    let test = context(0x200, &[0x0070_0771]);
    let packets = [killing(control), vec![surface, test, words]].concat();
    let mut rendered = Rendered::default();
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
    rendered.add(Target {
        address: DEPTH,
        layout,
    });
    build_over(&packets, &rendered, (true, true))
}

/// GTA VI's depth view with `STENCIL_READ_ONLY` (`DB_DEPTH_VIEW` 0x2000000, run p23diag2): the
/// stencil test is drawn, and writes no stencil whatever its operations say; `Z_READ_ONLY` writes
/// no depth.
#[test]
fn a_read_only_view_writes_no_stencil_or_depth() {
    let draw = |view: u32, control: u32| {
        let words = context(0x10b, &[0x0003_3030, 0x01ff_ff80, 0x01ff_ff80]);
        let surface = depth(DEPTH, STENCIL, SIZE, 0);
        let packets = [colored(), vec![surface, context(0x200, &[control])]].concat();
        let packets = [packets, vec![words, context(0x002, &[view])]].concat();
        let mut rendered = Rendered::default();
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
        let address = DEPTH;
        rendered.add(Target { address, layout });
        build_over(&packets, &rendered, (true, true))
            .expect("built")
            .expect("pixels")
            .request
    };
    let writes = |request: &crate::services::renderer::request::DrawRequest| {
        let (front, back) = request.stencil.expect("a stencil test");
        (front.write_mask, back.write_mask)
    };
    assert_eq!(writes(&draw(0, 0x0070_0771)), (0xff, 0xff));
    assert_eq!(writes(&draw(0x200_0000, 0x0070_0771)), (0, 0));
    // The depth test and write (0x7007b3: both tests and the write), read-only: no write.
    assert!(draw(0, 0x0070_0777).depth_test.write);
    assert!(!draw(0x100_0000, 0x0070_0777).depth_test.write);
}

#[test]
fn a_colour_draw_whose_program_discards_is_drawn_whatever_the_kill_bit() {
    // Late tests (0), early tests (0x10, GTA VI's), and early tests with KILL_ENABLE (0x50).
    for control in [0, 0x10, 0x50] {
        let made = build(&killing(control)).expect("drawn").expect("pixels");
        assert!(made.request.pixel.is_some(), "{control:#x}");
        assert!(made.request.depth.is_none(), "{control:#x}");
    }
    // Testing depth before the program whatever it does (bit 7) is still refused by name.
    refused(&killing(0x90), &["0x203", "0x90"]);
}

#[test]
fn a_discard_in_a_draw_that_writes_stencil_needs_the_tests_after_the_program() {
    let error = stenciled(0x10).err().expect("refused");
    for part in ["discards", "writes depth or stencil", "0x203", "0x10"] {
        assert!(error.contains(part), "{part}: {error}");
    }
    for control in [0, 0x50] {
        let made = stenciled(control).expect("drawn").expect("pixels");
        assert!(made.request.pixel.is_some(), "{control:#x}");
        assert!(made.request.stencil.is_some(), "{control:#x}");
    }
}

/// GTA VI's draws read a depth and stencil surface with write bases of 0 (p26diag): a plane the
/// view makes read-only is never written, so its write base is not read; a plane that is
/// written still needs its write base to be its read base.
#[test]
fn a_write_base_of_a_read_only_plane_names_nothing() {
    let with = |view: u32| {
        let zero = [context(0x14, &[0, 0]), context(0x1c, &[0, 0])].concat();
        let packets = [colored(), vec![depth(DEPTH, STENCIL, SIZE, 0), zero]].concat();
        let packets = [
            packets,
            vec![context(0x200, &[0x0070_0771]), context(0x2, &[view])],
        ];
        let mut rendered = Rendered::default();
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
        rendered.add(Target {
            address: DEPTH,
            layout,
        });
        build_over(&packets.concat(), &rendered, (true, true)).map(|_| ())
    };
    assert_eq!(with(0x300_0000), Ok(()));
    for view in [0, 0x100_0000, 0x200_0000] {
        let error = with(view).expect_err("a written plane has no write base");
        assert!(
            error.contains("and written at 0x0 and 0x0"),
            "{view:#x}: {error}"
        );
    }
}

/// GTA VI's `0x810` (early depth order and `ALPHA_TO_MASK_DISABLE`, p26diag) runs nothing more
/// than `0x10`; bit 11 with a bit that makes the program run is still refused.
#[test]
fn alpha_to_mask_disable_makes_nothing_run() {
    let with = |control: u32| build(&and(colored(), context(0x203, &[control])));
    let made = with(0x810).expect("drawn").expect("pixels");
    assert!(made.request.pixel.is_some() && !made.request.colors.is_empty());
    let error = with(0x890).err().expect("coverage to mask is refused");
    assert!(error.contains("0x203"), "{error}");
}
