//! The stencil test in the device's terms. The registers keep two values per face, one the
//! test compares with and one the operations use; the device has one reference. A replace with
//! the operation value (4) is exact when the bits it writes are the test value's, or when the
//! test reads no reference (it never or always passes, or compares no bits) and nothing
//! replaces with the test value: the reference is then the operation value. Any other mix is
//! refused by name.
//! reference-matched: shadPS4Plus `renderer_vulkan/liverpool_to_vk.cpp:18-42` (the operations);
//! shadPS4 `renderer_vulkan/vk_rasterizer.cpp:1594-1621` (a face whose operations replace with
//! the operation value takes it as its reference; where the test needs the other value too it
//! warns and compares with the wrong one, which psxrs refuses instead).

use ash::vk;

use crate::model::Error;
use crate::model::stencil_state::{Stencil, StencilFace};

/// The operations that replace with the test value and with the operation value.
const REPLACE_TEST: u32 = 3;
const REPLACE_OPERATION: u32 = 4;
/// The compare numbers that read no reference: never and always pass.
const NEVER: u32 = 0;
const ALWAYS: u32 = 7;

/// The value the device's one reference holds for `face`.
fn reference(face: &StencilFace) -> Result<u32, Error> {
    let operations = [face.fail, face.pass, face.depth_fail];
    let same = (face.test_value ^ face.operation_value) & face.write_mask == 0;
    if !operations.contains(&REPLACE_OPERATION) || same {
        return Ok(face.test_value);
    }
    let tested = ![NEVER, ALWAYS].contains(&face.compare) && face.mask != 0;
    if !tested && !operations.contains(&REPLACE_TEST) {
        return Ok(face.operation_value);
    }
    Err(Error::Unsupported(format!(
        "a stencil replace with {:#x} while the test compares with {:#x} (compare {}, mask \
         {:#x}, write mask {:#x})",
        face.operation_value, face.test_value, face.compare, face.mask, face.write_mask
    )))
}

fn operation(number: u32, face: &StencilFace) -> Result<vk::StencilOp, Error> {
    use vk::StencilOp as Op;
    let refuse = |what: String| Err(Error::Unsupported(what));
    let by_one = |op: Op| match face.operation_value {
        1 => Ok(op),
        value => refuse(format!("a stencil operation that adds {value}")),
    };
    match number {
        0 => Ok(Op::KEEP),
        1 => Ok(Op::ZERO),
        // `reference` makes the one reference serve both.
        REPLACE_TEST | REPLACE_OPERATION => Ok(Op::REPLACE),
        5 => by_one(Op::INCREMENT_AND_CLAMP),
        6 => by_one(Op::DECREMENT_AND_CLAMP),
        7 => Ok(Op::INVERT),
        8 => by_one(Op::INCREMENT_AND_WRAP),
        9 => by_one(Op::DECREMENT_AND_WRAP),
        other => refuse(format!("stencil operation {other}")),
    }
}

fn face(face: &StencilFace) -> Result<vk::StencilOpState, Error> {
    Ok(vk::StencilOpState {
        fail_op: operation(face.fail, face)?,
        pass_op: operation(face.pass, face)?,
        depth_fail_op: operation(face.depth_fail, face)?,
        // The compare numbers are the device's: never, less, equal, ..., always.
        compare_op: vk::CompareOp::from_raw(face.compare as i32),
        compare_mask: face.mask,
        write_mask: face.write_mask,
        reference: reference(face)?,
    })
}

/// The front and back state of the stencil test.
pub(super) fn state(stencil: &Stencil) -> Result<(vk::StencilOpState, vk::StencilOpState), Error> {
    Ok((face(&stencil.front)?, face(&stencil.back)?))
}

#[cfg(test)]
#[path = "tests/stencil.rs"]
mod tests;
