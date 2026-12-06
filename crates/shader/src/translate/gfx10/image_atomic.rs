//! Image atomics of one word (`formats/gfx10/lower/image.rs` lets only those through; a
//! compare-swap reads the data register and the one after it). With `glc` the lowering names
//! the data register as the destination too: it gets the texel the atomic found, 0 where it
//! didn't run.

use crate::constants::gfx10_opcodes::mimg;
use crate::model::{
    Error, Instruction, Operand, Operation, ShapedImage, TexelAtomic, ValueId, ValueKind,
};
use crate::translate::Translator;

/// The operation of an atomic's opcode.
fn operation(number: u16) -> Option<TexelAtomic> {
    Some(match number {
        mimg::IMAGE_ATOMIC_ADD => TexelAtomic::Add,
        mimg::IMAGE_ATOMIC_SUB => TexelAtomic::Subtract,
        mimg::IMAGE_ATOMIC_SMIN => TexelAtomic::SignedMin,
        mimg::IMAGE_ATOMIC_UMIN => TexelAtomic::UnsignedMin,
        mimg::IMAGE_ATOMIC_SMAX => TexelAtomic::SignedMax,
        mimg::IMAGE_ATOMIC_UMAX => TexelAtomic::UnsignedMax,
        mimg::IMAGE_ATOMIC_AND => TexelAtomic::And,
        mimg::IMAGE_ATOMIC_OR => TexelAtomic::Or,
        mimg::IMAGE_ATOMIC_XOR => TexelAtomic::Xor,
        mimg::IMAGE_ATOMIC_SWAP => TexelAtomic::Swap,
        mimg::IMAGE_ATOMIC_INC => TexelAtomic::Increment,
        mimg::IMAGE_ATOMIC_DEC => TexelAtomic::Decrement,
        _ => return None,
    })
}

impl Translator<'_> {
    /// The word in the data register, combined with the texel at the coordinates.
    pub(super) fn atomic_texel(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
        image: ValueId,
        number: u16,
    ) -> Result<(), Error> {
        let mut cursor = self.addresses(instruction, &control, false)?;
        let coordinates = self.take(instruction, &mut cursor, control.shape.coordinates())?;
        let value = self.read(instruction, instruction.sources[1])?;
        let Operand::Vgpr(data) = instruction.sources[1] else {
            return Err(self.untranslated(instruction));
        };
        let op = match number {
            mimg::IMAGE_ATOMIC_CMPSWAP => TexelAtomic::CompareSwap {
                compare: self.read(instruction, Operand::Vgpr(data.wrapping_add(1)))?,
            },
            _ => operation(number).ok_or_else(|| self.untranslated(instruction))?,
        };
        self.check_effect(instruction)?;
        let lane = self.lane()?;
        let guard = (self.known(lane) != Some(true)).then_some(lane);
        let result = match instruction.destination {
            Operand::None => None,
            _ => Some(self.word(ValueKind::UpdateResult)?),
        };
        self.program.block.push(Operation::AtomicTexel {
            image,
            coordinates,
            op,
            value,
            guard,
            result,
        });
        if let Some(result) = result {
            self.write(instruction, instruction.destination, result)?;
        }
        Ok(())
    }
}
