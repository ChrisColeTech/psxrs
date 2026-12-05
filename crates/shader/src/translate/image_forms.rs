//! The gfx7 MIMG opcodes with a rule. The sample forms are `model::image_form`'s.

use crate::constants::opcodes::mimg;
pub(super) use crate::model::image_form::{LevelSource, SampleForm, sample_form};

/// `image_load` and `image_load_mip`: whether the address ends with a mip level.
pub(super) fn load_has_level(opcode: u16) -> Option<bool> {
    match opcode {
        mimg::IMAGE_LOAD => Some(false),
        mimg::IMAGE_LOAD_MIP => Some(true),
        _ => None,
    }
}

pub(super) fn has_translation(opcode: u16) -> bool {
    sample_form(opcode).is_some()
        || load_has_level(opcode).is_some()
        || opcode == mimg::IMAGE_GET_RESINFO
}
