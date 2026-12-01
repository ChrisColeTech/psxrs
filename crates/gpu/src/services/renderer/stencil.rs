//! The stencil test in the device's terms. The registers keep two values per face, one the
//! test compares with and one the operations use; the device has one reference, so an
//! operation that needs the other value is refused by name unless the two are equal.
//! reference-matched: shadPS4Plus `renderer_vulkan/liverpool_to_vk.cpp:18-42` (the operations).

use ash::vk;

use crate::model::Error;
use crate::model::stencil_state::{Stencil, StencilFace};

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
        3 => Ok(Op::REPLACE),
        4 if face.operation_value == face.test_value => Ok(Op::REPLACE),
        4 => refuse(format!(
            "a stencil replace with {:#x} while the test compares with {:#x}",
            face.operation_value, face.test_value
        )),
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
        reference: face.test_value,
    })
}

/// The front and back state of the stencil test.
pub(super) fn state(stencil: &Stencil) -> Result<(vk::StencilOpState, vk::StencilOpState), Error> {
    Ok((face(&stencil.front)?, face(&stencil.back)?))
}
