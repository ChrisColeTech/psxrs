use ash::vk;

use super::state;
use crate::model::stencil_state::{Stencil, StencilFace};

/// A face that replaces with the operation value when both tests pass.
fn face(compare: u32, test_value: u32, mask: u32, operation_value: u32) -> StencilFace {
    StencilFace {
        fail: 0,
        pass: 4,
        depth_fail: 0,
        compare,
        test_value,
        mask,
        write_mask: 0xff,
        operation_value,
    }
}

fn reference(face: StencilFace) -> Result<u32, String> {
    let stencil = Stencil {
        front: face,
        back: face,
    };
    let found = state(&stencil).map_err(|error| error.to_string())?;
    assert_eq!(found.0.pass_op, vk::StencilOp::REPLACE);
    Ok(found.0.reference)
}

/// A replace with the operation value is exact when the test reads no reference, or when the
/// bits written are the test value's; otherwise the two values clash and it is refused by name.
#[test]
fn a_replace_with_the_operation_value_is_exact_or_refused() {
    const ALWAYS: u32 = 7;
    const EQUAL: u32 = 2;
    assert_eq!(reference(face(ALWAYS, 4, 0xff, 0)), Ok(0));
    assert_eq!(reference(face(EQUAL, 4, 0, 0)), Ok(0), "no bits compared");
    assert_eq!(reference(face(EQUAL, 4, 0xff, 4)), Ok(4));
    let masked = StencilFace {
        write_mask: 0xf0,
        ..face(EQUAL, 0x14, 0xff, 0x1f)
    };
    assert_eq!(reference(masked), Ok(0x14), "the written bits agree");
    let clash = reference(face(EQUAL, 4, 0xff, 0)).expect_err("refused");
    assert!(clash.contains("a stencil replace with 0x0 while the test compares with 0x4"));
    let both = StencilFace {
        fail: 3,
        ..face(ALWAYS, 4, 0xff, 0)
    };
    assert!(reference(both).is_err(), "both values replace");
}
