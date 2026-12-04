use super::{COMPARE_EQUAL, COMPARE_GREATER};
use crate::constants::gfx10::FRACT_LIMIT;
use crate::constants::gfx10_opcodes::{vop1, vop2, vop3};
use crate::constants::{HALF_BITS, SIGN_BIT};
use crate::model::{
    BinaryOp as Op, Control, Domain, Error, Instruction, TernaryOp, UnaryOp, ValueId, ValueKind,
};
use crate::translate::Translator;

const AT_LEAST: u8 = COMPARE_EQUAL | COMPARE_GREATER;
const SIGNED_MAXIMUM: u32 = 0x7fff_ffff;
const HALF_MASK: u32 = 0xffff;

/// Integer operations that are `(a first b) second c`.
pub(super) fn chained(operation: (&'static str, u16)) -> Option<[Op; 2]> {
    Some(match operation {
        ("vop3", vop3::V_AND_OR_B32) => [Op::And, Op::Or],
        ("vop3", vop3::V_OR3_B32) => [Op::Or, Op::Or],
        ("vop3", vop3::V_XOR3_B32) => [Op::Xor, Op::Xor],
        ("vop3", vop3::V_ADD3_U32) => [Op::Add, Op::Add],
        ("vop3", vop3::V_LSHL_OR_B32) => [Op::ShiftLeft, Op::Or],
        ("vop3", vop3::V_ADD_LSHL_U32) => [Op::Add, Op::ShiftLeft],
        ("vop3", vop3::V_XAD_U32) => [Op::Xor, Op::Add],
        _ => return None,
    })
}

impl Translator<'_> {
    /// One vector operation: its sources, its result, then the result modifiers.
    pub(super) fn gfx10_vector(
        &mut self,
        instruction: &Instruction,
        operation: (&'static str, u16),
        float_result: bool,
    ) -> Result<(), Error> {
        let float_sources = float_result
            || [
                ("vop1", vop1::V_CVT_FLR_I32_F32),
                ("vop2", vop2::V_CVT_PKRTZ_F16_F32),
                ("vop3", vop3::V_CVT_PKNORM_I16_F32),
                ("vop3", vop3::V_CVT_PKNORM_U16_F32),
            ]
            .contains(&operation);
        let count = match operation {
            ("vop1", _) => 1,
            ("vop3", vop3::V_MED3_F32 | vop3::V_LSHL_ADD_U32) => 3,
            _ if chained(operation).is_some() => 3,
            _ => 2,
        };
        let first = self.source(instruction, 0, float_sources)?;
        let mut sources = [first; 3];
        for (index, source) in sources.iter_mut().enumerate().take(count).skip(1) {
            *source = self.source(instruction, index, float_sources)?;
        }
        if let Control::Halves(parts) = instruction.control {
            for (source, part) in sources.iter_mut().zip(parts) {
                *source = match part {
                    None => *source,
                    Some(0) => self.with(Op::And, *source, HALF_MASK)?,
                    Some(_) => self.with(Op::ShiftRightLogical, *source, HALF_BITS)?,
                };
            }
        }
        if operation == ("vop2", vop2::V_FMAC_F32) {
            sources[2] = self.read(instruction, instruction.destination)?;
        }
        let result = match (operation, sources) {
            (("vop2", vop2::V_ADD_NC_U32), [a, b, _]) => self.binary(Op::Add, a, b)?,
            (("vop2", vop2::V_SUB_NC_U32), [a, b, _]) => self.binary(Op::Subtract, a, b)?,
            (("vop2", vop2::V_SUBREV_NC_U32), [a, b, _]) => self.binary(Op::Subtract, b, a)?,
            // Unlike `v_mac_f32`, this rounds once.
            (("vop2", vop2::V_FMAC_F32), operands) => self.word(ValueKind::Ternary {
                op: TernaryOp::FusedMultiplyAdd,
                operands,
            })?,
            (("vop3", vop3::V_MUL_HI_I32), [a, b, _]) => {
                self.binary(Op::MultiplyHighSigned, a, b)?
            }
            (("vop3", vop3::V_LSHL_ADD_U32), [a, b, c]) => {
                let shifted = self.binary(Op::ShiftLeft, a, b)?;
                self.binary(Op::Add, shifted, c)?
            }
            (operation, [a, b, c]) if let Some([first, second]) = chained(operation) => {
                let partial = self.binary(first, a, b)?;
                self.binary(second, partial, c)?
            }
            (("vop3", vop3::V_MED3_F32), operands) => self.median(operands)?,
            (("vop1", vop1::V_FRACT_F32), [x, ..]) => self.fraction(x)?,
            (("vop1", vop1::V_SIN_F32), [x, ..]) => self.turns(UnaryOp::SinTurns, x)?,
            (("vop1", vop1::V_COS_F32), [x, ..]) => self.turns(UnaryOp::CosTurns, x)?,
            (("vop1", vop1::V_CVT_FLR_I32_F32), [x, ..]) => self.floor_to_signed(x)?,
            (("vop2", vop2::V_CVT_PKRTZ_F16_F32), [low, high, _]) => {
                self.packed_halves([low, high])?
            }
            (("vop3", number), [low, high, _]) => {
                let low = self.packed_half(instruction, number, low)?;
                let high = self.packed_half(instruction, number, high)?;
                self.halves([low, high])?
            }
            _ => return Err(self.untranslated(instruction)),
        };
        let result = self.modified(instruction, float_result, result)?;
        self.write(instruction, instruction.destination, result)
    }

    /// Two 16-bit values as the low and high half of a word.
    fn halves(&mut self, [low, high]: [ValueId; 2]) -> Result<ValueId, Error> {
        let shift = self.constant(HALF_BITS)?;
        let high = self.binary(Op::ShiftLeft, high, shift)?;
        self.binary(Op::Or, low, high)
    }

    /// x - floor(x), which stays below 1.0: a tiny negative x would otherwise round up to
    /// it. The compare is false for NaN, which is kept.
    fn fraction(&mut self, x: ValueId) -> Result<ValueId, Error> {
        let floor = self.unary(UnaryOp::Floor, x)?;
        let fraction = self.binary(Op::FloatSubtract, x, floor)?;
        let limit = self.constant(FRACT_LIMIT)?;
        let above = self.compare_values(Domain::Float, AT_LEAST, fraction, limit)?;
        self.select(above, limit, fraction)
    }

    /// Sine and cosine take any number of turns on gfx10; gfx7 programs reduce it first.
    /// Vulkan only says how exact its functions are for half a turn each way, and
    /// `x - round(x)` is that part of x without any rounding error.
    fn turns(&mut self, function: UnaryOp, x: ValueId) -> Result<ValueId, Error> {
        let whole = self.unary(UnaryOp::RoundEven, x)?;
        let part = self.binary(Op::FloatSubtract, x, whole)?;
        self.unary(function, part)
    }

    /// The floor as a signed integer, saturated. NaN gives the largest integer of its sign.
    pub(in crate::translate) fn floor_to_signed(&mut self, x: ValueId) -> Result<ValueId, Error> {
        let floor = self.unary(UnaryOp::Floor, x)?;
        let number = self.unary(UnaryOp::FloatToSigned, floor)?;
        let shift = self.constant(SIGN_BIT.trailing_zeros())?;
        let sign = self.binary(Op::ShiftRightLogical, x, shift)?;
        let limit = self.constant(SIGNED_MAXIMUM)?;
        let special = self.binary(Op::Add, limit, sign)?;
        let nan = self.is_nan(x)?;
        self.select(nan, special, number)
    }
}
