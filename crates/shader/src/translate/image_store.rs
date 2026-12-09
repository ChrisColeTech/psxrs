//! gfx7's `image_store` and `image_store_mip` (`translate/images.rs`). The data is the
//! instruction's destination registers, enabled channels in order; the T# is its resource
//! operand. A draw's store is still refused by `shader::compile`: its places need a dispatch's
//! check (`compile_dispatch`), which is how the wave model runs one.

use super::super::Translator;
use super::super::image_address::Cursor;
use crate::constants::opcodes::mimg;
use crate::model::{Error, ImageControl, Instruction, Operand, Operation};

/// A layer is the third coordinate.
const LAYER_COORDINATE: u8 = 2;

impl Translator<'_> {
    pub(super) fn store_image(
        &mut self,
        instruction: &Instruction,
        control: ImageControl,
        address: u8,
        opcode: u16,
    ) -> Result<(), Error> {
        let face = address.wrapping_add(LAYER_COORDINATE);
        let layered = control.declare_array || self.holds_face(face);
        let (image, shape) = self.image_resource(instruction, control, layered)?;
        let mut cursor = Cursor::at(address);
        let coordinates = self.take(instruction, &mut cursor, shape.coordinates())?;
        let level = match opcode {
            mimg::IMAGE_STORE_MIP => Some(self.take_one(instruction, &mut cursor)?),
            _ => None,
        };
        let Operand::Vgpr(first) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        let zero = self.constant(0)?;
        let mut values = [zero; 4];
        let enabled = (0u32..4).filter(|channel| control.data_mask >> channel & 1 != 0);
        for (index, channel) in enabled.enumerate() {
            let register = first
                .checked_add(index as u8)
                .ok_or_else(|| self.untranslated(instruction))?;
            values[channel as usize] = self.read(instruction, Operand::Vgpr(register))?;
        }
        self.check_effect(instruction)?;
        let lane = self.lane()?;
        let guard = (self.known(lane) != Some(true)).then_some(lane);
        self.program.block.push(Operation::StoreTexel {
            image,
            coordinates,
            level,
            values,
            guard,
        });
        Ok(())
    }
}
