//! `image_store` and `image_store_mip`.

use crate::constants::HALF_BITS;
use crate::model::{
    BinaryOp, Error, Instruction, Operand, Operation, ShapedImage, UnaryOp, ValueId,
};
use crate::translate::Translator;

impl Translator<'_> {
    /// The data registers' channels as four float words. The data mask says which channels
    /// the registers hold, in order; a channel it leaves out is stored as 0 (shadPS4
    /// `vector_memory.cpp` IMAGE_STORE and rps5e `ps5gpu/src/shader/image.rs:1090-1112` agree).
    /// With `d16` two channels share a register, low half first, each a 16-bit float (the
    /// image is declared with float texels).
    fn store_channels(
        &mut self,
        instruction: &Instruction,
        control: &ShapedImage,
    ) -> Result<[ValueId; 4], Error> {
        let Operand::Vgpr(first) = instruction.sources[1] else {
            return Err(self.untranslated(instruction));
        };
        let zero = self.constant(0)?;
        let mut values = [zero; 4];
        let enabled = (0usize..4).filter(|channel| control.data_mask >> channel & 1 != 0);
        for (index, channel) in (0u8..).zip(enabled) {
            let (offset, half) = match control.half_data {
                true => (index / 2, index % 2),
                false => (index, 0),
            };
            let register = first
                .checked_add(offset)
                .ok_or_else(|| self.untranslated(instruction))?;
            let word = self.read(instruction, Operand::Vgpr(register))?;
            values[channel] = match (control.half_data, half) {
                (false, _) => word,
                (true, 0) => self.unary(UnaryOp::HalfToFloat, word)?,
                (true, _) => {
                    let high = self.with(BinaryOp::ShiftRightLogical, word, HALF_BITS)?;
                    self.unary(UnaryOp::HalfToFloat, high)?
                }
            };
        }
        Ok(values)
    }

    /// A texel store: the coordinates, then with `level` the mip level.
    pub(super) fn store_texel(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
        image: ValueId,
        level: bool,
    ) -> Result<(), Error> {
        let mut cursor = self.addresses(instruction, &control, false)?;
        let coordinates = self.take(instruction, &mut cursor, control.shape.coordinates())?;
        let level = match level {
            true => Some(self.take_one(instruction, &mut cursor)?),
            false => None,
        };
        let values = self.store_channels(instruction, &control)?;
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
