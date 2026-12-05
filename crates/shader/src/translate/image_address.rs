//! What a MIMG instruction's address registers hold. A sample reads consecutive registers in
//! the hardware's fixed order: the packed texel offset, the bias, the compare reference, the
//! derivatives, the coordinates, the level. Each is present only when the opcode has it.

use super::Translator;
use super::image_forms::{LevelSource, SampleForm};
use super::registers::Slot;
use crate::constants::{FIELD_OPERAND, TEXEL_OFFSET_BITS, TEXEL_OFFSET_STRIDE};
use crate::model::{Error, ImageShape, Instruction, Operand, SampleLevel, ValueId, ValueKind};

/// The address of one sample, read out of its registers.
pub(super) struct SampleAddress {
    pub coordinates: Vec<ValueId>,
    pub level: SampleLevel,
    pub compare: Option<ValueId>,
    pub offset: Option<[i8; 3]>,
    pub clamp: Option<ValueId>,
}

/// Where the addresses are.
enum Addresses<'a> {
    /// Consecutive registers from this one (gfx7).
    From(u8),
    /// Each register (gfx10, whose lowering lists them).
    Listed(&'a [u8]),
    /// Values already read: 16-bit addresses unpacked (gfx10's `a16`).
    Read(Vec<ValueId>),
}

/// Addresses, taken one at a time.
pub(super) struct Cursor<'a> {
    next: u8,
    addresses: Addresses<'a>,
}

impl<'a> Cursor<'a> {
    pub(super) fn at(register: u8) -> Self {
        Self {
            next: 0,
            addresses: Addresses::From(register),
        }
    }

    pub(super) fn list(registers: &'a [u8]) -> Self {
        Self {
            next: 0,
            addresses: Addresses::Listed(registers),
        }
    }

    pub(super) fn read(values: Vec<ValueId>) -> Self {
        Self {
            next: 0,
            addresses: Addresses::Read(values),
        }
    }
}

impl Translator<'_> {
    pub(super) fn take(
        &mut self,
        instruction: &Instruction,
        cursor: &mut Cursor<'_>,
        count: usize,
    ) -> Result<Vec<ValueId>, Error> {
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(self.take_one(instruction, cursor)?);
        }
        Ok(values)
    }

    pub(super) fn take_one(
        &mut self,
        instruction: &Instruction,
        cursor: &mut Cursor<'_>,
    ) -> Result<ValueId, Error> {
        let index = cursor.next;
        cursor.next = index.wrapping_add(1);
        let register = match &cursor.addresses {
            Addresses::From(first) => Some(first.wrapping_add(index)),
            Addresses::Listed(list) => list.get(usize::from(index)).copied(),
            Addresses::Read(values) => match values.get(usize::from(index)) {
                Some(value) => return Ok(*value),
                None => None,
            },
        };
        let Some(register) = register else {
            let reason = "the instruction has fewer addresses than its form reads";
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        self.read(instruction, Operand::Vgpr(register))
    }

    /// Whether a register holds a cube face number, a `v_cubeid_f32` result. A program only
    /// computes one to address a cube's faces with it.
    pub(super) fn holds_face(&self, register: u8) -> bool {
        let mut id = match self.registers.vgpr.get(usize::from(register)) {
            Some(Slot::Value(id)) => *id,
            _ => return false,
        };
        // A write under a predicate is a select; its written arm is what a later user sees.
        loop {
            if self.faces.contains(&id) {
                return true;
            }
            match self.program.values.get(id.0 as usize).map(|v| &v.kind) {
                Some(ValueKind::Select { if_true, .. }) => id = *if_true,
                _ => return false,
            }
        }
    }

    /// The packed offset as whole texels per coordinate. A module can only carry it as a
    /// constant, so the register must hold one. A register written while the lane might be
    /// off holds a select; the sample runs under the same predicate and sees the written arm.
    fn texel_offset(&self, instruction: &Instruction, value: ValueId) -> Result<[i8; 3], Error> {
        let mut kind = &self.program.value(value)?.kind;
        while let ValueKind::Select { if_true, .. } = kind {
            kind = &self.program.value(*if_true)?.kind;
        }
        let ValueKind::Constant(packed) = kind else {
            let reason = "the texel offset is computed; only a constant one is translated";
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let spare = i8::BITS - TEXEL_OFFSET_BITS;
        // Sign-extend each 6-bit field.
        Ok([0, 1, 2].map(|axis| {
            let field = (packed >> (axis * TEXEL_OFFSET_STRIDE)) as u8;
            ((field << spare) as i8) >> spare
        }))
    }

    pub(super) fn sample_address(
        &mut self,
        instruction: &Instruction,
        cursor: &mut Cursor<'_>,
        form: SampleForm,
        shape: ImageShape,
    ) -> Result<SampleAddress, Error> {
        let offset = match form.offset {
            true => {
                let packed = self.take_one(instruction, cursor)?;
                Some(self.texel_offset(instruction, packed)?)
            }
            false => None,
        };
        let bias = match form.level {
            LevelSource::Bias => Some(self.take_one(instruction, cursor)?),
            _ => None,
        };
        let compare = match form.compare {
            true => Some(self.take_one(instruction, cursor)?),
            false => None,
        };
        let gradient = match form.level {
            LevelSource::Gradient => {
                let horizontal = self.take(instruction, cursor, shape.derivatives())?;
                let vertical = self.take(instruction, cursor, shape.derivatives())?;
                Some((horizontal, vertical))
            }
            _ => None,
        };
        let coordinates = self.take(instruction, cursor, shape.coordinates())?;
        let level = match (form.level, bias, gradient) {
            (LevelSource::Lod, ..) => SampleLevel::Lod(self.take_one(instruction, cursor)?),
            (LevelSource::Zero, ..) => SampleLevel::Zero,
            (_, Some(bias), _) => SampleLevel::Bias(bias),
            (_, _, Some((horizontal, vertical))) => SampleLevel::Gradient {
                horizontal,
                vertical,
            },
            _ => SampleLevel::Implicit,
        };
        let clamp = match form.clamp {
            true => Some(self.take_one(instruction, cursor)?),
            false => None,
        };
        Ok(SampleAddress {
            coordinates,
            level,
            compare,
            offset,
            clamp,
        })
    }
}
