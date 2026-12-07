//! Whether lane 0 of the wave is on in EXEC, for an EXEC that is made of constants and the
//! lane's place in its wave (`s_mov_b64 exec, 1`: the wave's lane 0 and no other). A wave's
//! EXEC with lane 0 on has a lane, and the first lane that is on is lane 0.
//!
//! The expression is evaluated for lane 0: the only use of the thread's number allowed is the
//! lane's place (the number's low bits, which are 0 for the first lane of a wave in a group
//! that is one row), and anything else the expression reads makes the answer unknown.

use crate::model::{BinaryOp, Input, ShaderStage, ValueId, ValueKind};
use crate::translate::Translator;

/// At most this many values are looked at.
const VALUES: usize = 256;

impl Translator<'_> {
    /// Whether the EXEC value `exec` holds for lane 0 of the wave, when that is known.
    pub(in crate::translate) fn lane_zero_on(&self, exec: ValueId) -> bool {
        let group = matches!(self.binary.stage, ShaderStage::Compute | ShaderStage::Mesh);
        let [_, height, depth] = self.binary.registers.workgroup_size;
        if !group || height > 1 || depth > 1 {
            return false;
        }
        let mut looked = 0;
        self.at_lane_zero(exec, &mut looked) == Some(1)
    }

    /// The value `id` has in lane 0 of the wave: a word, or a lane bit as 0 or 1.
    fn at_lane_zero(&self, id: ValueId, looked: &mut usize) -> Option<u32> {
        *looked += 1;
        if *looked > VALUES {
            return None;
        }
        match self.kind_of(id)?.clone() {
            ValueKind::Constant(word) => Some(word),
            ValueKind::Flag(bit) => Some(u32::from(bit)),
            ValueKind::Binary {
                op: BinaryOp::And,
                left,
                right,
            } if self.is_thread_number(left) => {
                let lanes = self.binary.registers.wave_size;
                let mask = self.at_lane_zero(right, looked)?;
                (mask == lanes - 1).then_some(0)
            }
            ValueKind::Binary { op, left, right } => {
                let (left, right) = (
                    self.at_lane_zero(left, looked)?,
                    self.at_lane_zero(right, looked)?,
                );
                op.evaluate(left, right)
            }
            ValueKind::Compare {
                domain,
                mask,
                left,
                right,
            } => {
                let (left, right) = (
                    self.at_lane_zero(left, looked)?,
                    self.at_lane_zero(right, looked)?,
                );
                Some(u32::from(domain.compare(mask, left, right)))
            }
            ValueKind::Logic { op, left, right } => {
                let (left, right) = (
                    self.at_lane_zero(left, looked)? != 0,
                    self.at_lane_zero(right, looked)? != 0,
                );
                Some(u32::from(op.evaluate(left, right)))
            }
            ValueKind::LogicNot { value } => {
                Some(u32::from(self.at_lane_zero(value, looked)? == 0))
            }
            _ => None,
        }
    }

    fn is_thread_number(&self, id: ValueId) -> bool {
        matches!(self.kind_of(id), Some(ValueKind::Input(Input::ThreadId(0))))
    }
}
