use super::{COMPARE_EQUAL, COMPARE_GREATER};
use crate::constants::gfx10::FRACT_LIMIT;
use crate::constants::gfx10_opcodes::{vop1, vop2, vop3};
use crate::constants::{COMPARE_UNORDERED_BIT, HALF_BITS, SIGN_BIT};
use crate::model::{
    BinaryOp as Op, Domain, Error, Instruction, TernaryOp, UnaryOp, ValueId, ValueKind,
};
use crate::translate::Translator;

const AT_LEAST: u8 = COMPARE_EQUAL | COMPARE_GREATER;
const SIGNED_MAXIMUM: u32 = 0x7fff_ffff;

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
            _ => 2,
        };
        let first = self.source(instruction, 0, float_sources)?;
        let mut sources = [first; 3];
        for (index, source) in sources.iter_mut().enumerate().take(count).skip(1) {
            *source = self.source(instruction, index, float_sources)?;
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
            (("vop3", vop3::V_MED3_F32), operands) => self.median(operands)?,
            (("vop1", vop1::V_FRACT_F32), [x, ..]) => self.fraction(x)?,
            (("vop1", vop1::V_SIN_F32), [x, ..]) => self.turns(UnaryOp::SinTurns, x)?,
            (("vop1", vop1::V_COS_F32), [x, ..]) => self.turns(UnaryOp::CosTurns, x)?,
            (("vop1", vop1::V_CVT_FLR_I32_F32), [x, ..]) => self.floor_to_signed(x)?,
            (("vop2", vop2::V_CVT_PKRTZ_F16_F32), [low, high, _]) => {
                let halves = [self.half_toward_zero(low)?, self.half_toward_zero(high)?];
                self.halves(halves)?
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

    pub(super) fn is_nan(&mut self, value: ValueId) -> Result<ValueId, Error> {
        self.compare_values(Domain::Float, COMPARE_UNORDERED_BIT, value, value)
    }

    /// The middle of three, or the smallest number when any is NaN. The gfx7 rule does not
    /// treat NaN apart.
    fn median(&mut self, [a, b, c]: [ValueId; 3]) -> Result<ValueId, Error> {
        let low = self.binary(Op::FloatMinimum, a, b)?;
        let high = self.binary(Op::FloatMaximum, a, b)?;
        let capped = self.binary(Op::FloatMinimum, high, c)?;
        let median = self.binary(Op::FloatMaximum, low, capped)?;
        let smallest = self.binary(Op::FloatMinimum, low, c)?;
        let (first, second, third) = (self.is_nan(a)?, self.is_nan(b)?, self.is_nan(c)?);
        let any = self.or(first, second)?;
        let any = self.or(any, third)?;
        self.select(any, smallest, median)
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
    fn floor_to_signed(&mut self, x: ValueId) -> Result<ValueId, Error> {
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
