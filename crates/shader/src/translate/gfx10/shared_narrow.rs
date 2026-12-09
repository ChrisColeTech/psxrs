//! Bytes and halves of the shared memory. A load takes the bits at its byte address inside
//! the dword it falls in; a store changes only those bits, with two updates (clear, then set)
//! so that other threads' bytes of the same dword are kept. A half at the last byte of a dword
//! would reach into the next one, which is not followed: it takes the one byte (unproven).

use crate::constants::gfx10_opcodes::ds;
use crate::model::{BinaryOp as Op, Error, Instruction, SharedOp, ValueId};
use crate::translate::Translator;
use crate::translate::shared::Access;

/// Where a narrow load puts its bits.
#[derive(Clone, Copy, PartialEq)]
enum Into {
    Whole,
    Low,
    High,
}

/// Loads: bits, signed, and where they go.
const LOADS: [(u16, u32, bool, Into); 8] = [
    (ds::DS_READ_U8, 8, false, Into::Whole),
    (ds::DS_READ_I8, 8, true, Into::Whole),
    (ds::DS_READ_U16, 16, false, Into::Whole),
    (ds::DS_READ_I16, 16, true, Into::Whole),
    (ds::DS_READ_U8_D16, 8, false, Into::Low),
    (ds::DS_READ_U8_D16_HI, 8, false, Into::High),
    (ds::DS_READ_U16_D16, 16, false, Into::Low),
    (ds::DS_READ_U16_D16_HI, 16, false, Into::High),
];

/// Stores: bits, and whether they come from the data's high half.
const STORES: [(u16, u32, bool); 4] = [
    (ds::DS_WRITE_B8, 8, false),
    (ds::DS_WRITE_B16, 16, false),
    (ds::DS_WRITE_B8_D16_HI, 8, true),
    (ds::DS_WRITE_B16_D16_HI, 16, true),
];

const HALF: u32 = 16;
const LOW_HALF: u32 = 0xffff;

pub(super) fn has_rule(number: u16) -> bool {
    LOADS.iter().any(|row| row.0 == number) || STORES.iter().any(|row| row.0 == number)
}

fn mask(bits: u32) -> u32 {
    (1 << bits) - 1
}

impl Translator<'_> {
    /// The dword and the shift of the bits at byte address `bytes`.
    fn narrow_place(&mut self, bytes: ValueId) -> Result<(ValueId, ValueId), Error> {
        let dword = self.shared_dword(bytes)?;
        let byte = self.with(Op::And, bytes, 3)?;
        let shift = self.with(Op::ShiftLeft, byte, 3)?;
        Ok((dword, shift))
    }

    pub(super) fn shared_narrow(
        &mut self,
        instruction: &Instruction,
        number: u16,
        offset: u16,
    ) -> Result<(), Error> {
        if let Some((_, bits, high)) = STORES.iter().find(|row| row.0 == number) {
            self.before_shared(instruction, Access::Write(SharedOp::Store))?;
            let bytes = self.shared_address(instruction, u32::from(offset))?;
            let (dword, shift) = self.narrow_place(bytes)?;
            let mut data = self.read(instruction, instruction.sources[1])?;
            if *high {
                data = self.with(Op::ShiftRightLogical, data, HALF)?;
            }
            let data = self.with(Op::And, data, mask(*bits))?;
            let set = self.binary(Op::ShiftLeft, data, shift)?;
            let field = self.constant(mask(*bits))?;
            let field = self.binary(Op::ShiftLeft, field, shift)?;
            let clear = self.with(Op::Xor, field, u32::MAX)?;
            self.shared_update(instruction, SharedOp::And, dword, clear, false, false)?;
            self.shared_update(instruction, SharedOp::Or, dword, set, false, false)?;
            return Ok(());
        }
        let Some((_, bits, signed, into)) = LOADS.iter().find(|row| row.0 == number) else {
            return Err(self.untranslated(instruction));
        };
        self.before_shared(instruction, Access::Read)?;
        let bytes = self.shared_address(instruction, u32::from(offset))?;
        let (dword, shift) = self.narrow_place(bytes)?;
        let word = self.shared_load(instruction, dword)?;
        let moved = self.binary(Op::ShiftRightLogical, word, shift)?;
        let value = match signed {
            true => {
                let up = self.with(Op::ShiftLeft, moved, 32 - bits)?;
                self.with(Op::ShiftRightArithmetic, up, 32 - bits)?
            }
            false => self.with(Op::And, moved, mask(*bits))?,
        };
        let value = match into {
            Into::Whole => value,
            Into::Low | Into::High => {
                // A register nothing wrote has no bits a program can rely on; they are 0.
                let old = match self.current(instruction.destination) {
                    Some(_) => self.read(instruction, instruction.destination)?,
                    None => self.constant(0)?,
                };
                let (kept, value) = match into {
                    Into::Low => (self.with(Op::And, old, !LOW_HALF)?, value),
                    _ => (
                        self.with(Op::And, old, LOW_HALF)?,
                        self.with(Op::ShiftLeft, value, HALF)?,
                    ),
                };
                self.binary(Op::Or, kept, value)?
            }
        };
        self.write(instruction, instruction.destination, value)
    }
}
