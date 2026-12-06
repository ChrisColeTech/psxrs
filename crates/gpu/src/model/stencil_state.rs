//! The stencil test of a draw, read out of the registers as plain values.
//! reference-matched: shadPS4Plus `video_core/amdgpu/regs_depth.h:52-100` (depth control: the
//! stencil enable in bit 0, separate back-face state in bit 7, the front compare in bits 8-10
//! and the back one in 20-22; stencil control: six operations of four bits, front fail, pass,
//! depth-fail, then back; the reference word: test value, mask, write mask, operation value),
//! `regs.cpp:78` (stencil control at 0xa10b, the front and back reference words after it).

use super::Registers;
use crate::constants::registers::{DEPTH_CONTROL, STENCIL_CONTROL};

/// One face's stencil state, in the registers' own operation and compare numbers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StencilFace {
    /// What happens to the stencil value when the stencil test fails, when both tests pass,
    /// and when the depth test fails: 0 keep, 1 zero, 2 ones, 3 replace with the test value,
    /// 4 replace with the operation value, 5 and 6 add and subtract clamped, 7 invert, 8 and 9
    /// add and subtract wrapping, 10 and up logic operations.
    pub fail: u32,
    pub pass: u32,
    pub depth_fail: u32,
    pub compare: u32,
    pub test_value: u32,
    pub mask: u32,
    pub write_mask: u32,
    pub operation_value: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stencil {
    pub front: StencilFace,
    pub back: StencilFace,
}

fn face(control: u32, operations: u32, compare: u32, reference: u32) -> StencilFace {
    StencilFace {
        fail: operations & 0xf,
        pass: operations >> 4 & 0xf,
        depth_fail: operations >> 8 & 0xf,
        compare: control >> compare & 7,
        test_value: reference & 0xff,
        mask: reference >> 8 & 0xff,
        write_mask: reference >> 16 & 0xff,
        operation_value: reference >> 24,
    }
}

/// The stencil test, or `None` when it is off. Without separate back-face state the back
/// face uses the front's.
pub fn stencil(registers: &Registers) -> Option<Stencil> {
    let control = registers.get(DEPTH_CONTROL);
    let operations = registers.get(STENCIL_CONTROL);
    let references = [1, 2].map(|index| registers.get(STENCIL_CONTROL + index));
    from_words(control, operations, references)
}

/// The same from the words themselves: the depth control, the stencil control and the front
/// and back reference words. PS5's gfx10 context keeps them at the same offsets (rps5e
/// `render/regs.rs:46-48`, `0x10b` to `0x10d`).
pub fn from_words(control: u32, operations: u32, [front, back]: [u32; 2]) -> Option<Stencil> {
    if control & 1 == 0 {
        return None;
    }
    let front = face(control, operations, 8, front);
    let back = match control & 1 << 7 {
        0 => front,
        _ => face(control, operations >> 12, 20, back),
    };
    Some(Stencil { front, back })
}
