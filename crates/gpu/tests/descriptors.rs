#![allow(clippy::expect_used)]

use gpu::Registers;
use gpu::model::descriptors::{BufferView, Sampler, Texture, depth_target};
use gpu::model::stencil_state::stencil;

/// The stencil test is off until bit 0 of the depth control; the back face uses the front's
/// state unless bit 7 gives it its own; a target's stencil plane and its clear come from the
/// stencil info word, render control bit 1 and the stencil clear register.
#[test]
fn the_stencil_test_comes_from_its_registers() {
    let mut registers = Registers::new().expect("registers");
    registers.write(0xa200, &[0x776]).expect("depth control");
    assert_eq!(stencil(&registers), None, "bit 0 is clear");
    // Neptunia's clear: always pass, every outcome replaces with the test value 0.
    registers.write(0xa200, &[0x777]).expect("depth control");
    registers.write(0xa10b, &[0x333]).expect("operations");
    registers
        .write(0xa10c, &[0x00ff_ff00, 0x0412_3456])
        .expect("references");
    let state = stencil(&registers).expect("on");
    assert_eq!(state.back, state.front);
    let front = state.front;
    assert_eq!((front.fail, front.pass, front.depth_fail), (3, 3, 3));
    assert_eq!((front.compare, front.test_value), (7, 0));
    assert_eq!(
        (front.mask, front.write_mask, front.operation_value),
        (0xff, 0xff, 0)
    );
    registers.write(0xa200, &[0x30_0781]).expect("back face");
    registers.write(0xa10b, &[0x54_1333]).expect("operations");
    let back = stencil(&registers).expect("on").back;
    assert_eq!(
        (back.fail, back.pass, back.depth_fail, back.compare),
        (1, 4, 5, 3)
    );
    assert_eq!(
        (back.test_value, back.mask, back.write_mask),
        (0x56, 0x34, 0x12)
    );
    assert_eq!(back.operation_value, 4);
    registers
        .write(0xa010, &[3, 1])
        .expect("depth and stencil info");
    registers.write(0xa014, &[0x4000]).expect("write base");
    registers.write(0xa000, &[2]).expect("render control");
    registers.write(0xa00a, &[0x180]).expect("stencil clear");
    let target = depth_target(&registers).expect("a target");
    assert!(target.stencil);
    assert_eq!((target.clear, target.stencil_clear), (None, Some(0x80)));
}

/// A V#'s address is 44 bits across two words, its stride sits above it, and the formats are
/// in word 3; the bytes it covers are records of that stride.
#[test]
fn a_buffer_descriptor_reads_out() {
    let view = BufferView::from_words([0x8000_1000, 0x001c_0abc, 6, 0xfac | 7 << 12 | 13 << 15]);
    assert_eq!(view.address, 0xabc_8000_1000);
    assert_eq!((view.stride, view.records), (28, 6));
    assert_eq!((view.data_format, view.number_format), (13, 7));
    assert_eq!(view.bytes(), 168);
    let unstrided = BufferView::from_words([0x1000, 0, 40, 0]);
    assert_eq!(unstrided.bytes(), 40, "without a stride the count is bytes");
}

/// A T#'s address is in units of 256 bytes; sizes are stored minus one.
#[test]
fn a_texture_descriptor_reads_out() {
    let words = [
        0x0012_3456,
        0x3 | 10 << 20 | 9 << 26,
        1279 | 719 << 14,
        0xfac | 2 << 16 | 14 << 20 | 9 << 28,
        1343 << 13,
        0,
        0,
        0,
    ];
    let texture = Texture::from_words(words);
    assert_eq!(texture.address, 0x3_0012_3456 << 8);
    assert_eq!(
        (texture.width, texture.height, texture.pitch),
        (1280, 720, 1344)
    );
    assert_eq!((texture.data_format, texture.number_format), (10, 9));
    assert_eq!(texture.channels, [4, 5, 6, 7]);
    assert_eq!((texture.base_level, texture.last_level), (0, 2));
    assert_eq!((texture.tile_mode, texture.kind), (14, 9));
    assert!(!texture.padded && !texture.neo);
    let third = 1 << 25 | 13 << 28;
    let array = Texture::from_words([0, 5 << 8, 0, third, 11, 2 | 7 << 13, 1 << 24, 0]);
    assert!(array.padded && array.neo);
    assert_eq!((array.depth, array.least_level), (12, 5));
    assert_eq!((array.base_layer, array.last_layer), (2, 7));
    // Over a render target padded to whole tiles the texture shows its own top-left part;
    // over one of its own size (or a smaller one) it shows the whole target.
    assert_eq!(texture.part_of((1280, 768)), Some((1280, 720)));
    assert_eq!(texture.part_of((1344, 720)), Some((1280, 720)));
    assert_eq!(texture.part_of((1280, 720)), None);
    assert_eq!(texture.part_of((640, 360)), None);
}

/// An S#: three clamp modes and the anisotropy ratio in word 0, the least and greatest level
/// in word 1, the signed level bias and the filters in word 2.
#[test]
fn a_sampler_descriptor_reads_out() {
    let filters = 1 << 20 | 1 << 22 | 2 << 26;
    let axes = 2 << 3 | 1 << 6 | 3 << 9 | 7 << 12;
    let sampler = Sampler::from_words([axes, 0x180 | 0xd00 << 12, filters | 0x3f80, 0]);
    assert_eq!(sampler.ratio, 3);
    assert_eq!((sampler.levels, sampler.bias), ([0x180, 0xd00], -128));
    assert_eq!(sampler.clamp, [0, 2, 1]);
    assert_eq!((sampler.magnify, sampler.minify, sampler.mip), (1, 1, 2));
}

/// The depth target needs a format and a write address; its size is in tiles of eight, and
/// the render-control bit makes the draw clear it to the clear register's float.
#[test]
fn the_depth_target_comes_from_its_registers() {
    let mut registers = Registers::new().expect("registers");
    assert_eq!(depth_target(&registers), None, "no format, no target");
    registers.write(0xa010, &[3]).expect("info");
    assert_eq!(depth_target(&registers), None, "no address, no target");
    registers.write(0xa014, &[0x4000]).expect("write base");
    registers.write(0xa016, &[239 | 134 << 11]).expect("size");
    let target = depth_target(&registers).expect("a target");
    assert_eq!(target.address, 0x40_0000);
    assert_eq!(
        (target.pitch, target.height, target.format),
        (1920, 1080, 3)
    );
    assert_eq!(target.clear, None);
    registers.write(0xa000, &[1]).expect("render control");
    registers.write(0xa00b, &[1.0f32.to_bits()]).expect("clear");
    assert_eq!(depth_target(&registers).expect("a target").clear, Some(1.0));
}

/// A depth target with a stencil plane names the plane's address from
/// `DB_STENCIL_WRITE_BASE` (0xa015), as First Light's main target does (docs/16 §5.2: Z at
/// 0x86b218000, its plane at 0x86bb18000); without the stencil info bit it names none.
#[test]
fn a_depth_target_names_its_stencil_plane() {
    let mut registers = Registers::new().expect("registers");
    registers.write(0xa010, &[3]).expect("info");
    registers.write(0xa014, &[0x86b2180]).expect("z write base");
    registers
        .write(0xa015, &[0x86bb180])
        .expect("stencil write base");
    registers.write(0xa016, &[239 | 134 << 11]).expect("size");
    let target = depth_target(&registers).expect("a target");
    assert_eq!((target.stencil, target.stencil_plane), (false, None));
    registers.write(0xa011, &[1]).expect("stencil info");
    let target = depth_target(&registers).expect("a target");
    assert_eq!(target.address, 0x8_6b21_8000);
    assert_eq!(target.stencil_plane, Some(0x8_6bb1_8000));
}
