//! The gfx7 MIMG opcodes with a rule. The sample and gather forms are `model::image_form`'s.

use super::Translator;
use crate::constants::FIELD_FLAGS;
use crate::constants::opcodes::mimg;
pub(super) use crate::model::image_form::{LevelSource, SampleForm, gather_form, sample_form};
use crate::model::{Error, ImageShape, Instruction, SampleOp};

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
        || gather_form(opcode).is_some()
        || load_has_level(opcode).is_some()
        || opcode == mimg::IMAGE_GET_RESINFO
}

impl Translator<'_> {
    /// The channel a gfx7 gather reads: the data mask's one bit, as gfx10's
    /// (`gfx10/image_read.rs`). Vulkan gathers from level 0 only, so only `_lz` forms have a
    /// rule, of a 2D image or array; all four results are written.
    pub(super) fn gather_op(
        &self,
        instruction: &Instruction,
        form: SampleForm,
        shape: ImageShape,
        mask: u8,
    ) -> Result<SampleOp, Error> {
        let refuse = |reason: String| Err(self.error(instruction, FIELD_FLAGS, reason));
        if form.level != LevelSource::Zero {
            return refuse("a gather from a level Vulkan can't choose has no rule".into());
        }
        if !matches!(shape, ImageShape::Plane | ImageShape::Layers) {
            return refuse(format!("a gather of a {shape:?} image has no rule"));
        }
        if mask.count_ones() != 1 || (form.compare && mask != 1) {
            return refuse(format!("a gather of channels {mask:#x} has no rule"));
        }
        Ok(SampleOp::Gather(mask.trailing_zeros() as u8))
    }
}
