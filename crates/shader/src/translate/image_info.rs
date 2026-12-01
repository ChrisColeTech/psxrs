//! `image_get_resinfo`: the size of one mip level and the number of levels, as integers. The
//! address register holds the level; the data mask picks width, height, depth and level count.

use super::Translator;
use crate::constants::FIELD_FLAGS;
use crate::model::{Error, ImageControl, ImageShape, Instruction, Operand, ValueKind};

/// The third size is a depth, which only a 3D image has. What the hardware gives there for
/// other shapes (a layer count, a cube's faces) has not been established.
const DEPTH: u8 = 2;

impl Translator<'_> {
    pub(super) fn image_info(
        &mut self,
        instruction: &Instruction,
        control: ImageControl,
        address: u8,
    ) -> Result<(), Error> {
        let Operand::Vgpr(mut register) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        if control.texture_fail {
            return Err(self.error(instruction, FIELD_FLAGS, "tfe is not translated"));
        }
        let (image, shape) = self.image_resource(instruction, control, control.declare_array)?;
        let lod = self.read(instruction, Operand::Vgpr(address))?;
        for component in 0..4 {
            if control.data_mask & (1 << component) == 0 {
                continue;
            }
            if component == DEPTH && shape != ImageShape::Volume {
                let reason = "the third size of an image that is not 3D is not translated";
                return Err(self.error(instruction, FIELD_FLAGS, reason));
            }
            let value = self.word(ValueKind::ImageInfo {
                image,
                lod,
                component,
            })?;
            self.write(instruction, Operand::Vgpr(register), value)?;
            register = register.wrapping_add(1);
        }
        Ok(())
    }
}
