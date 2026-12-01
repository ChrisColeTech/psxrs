use crate::constants::HALF_BITS;
use crate::constants::gfx10::FIELD_COLOR_FORMAT;
use crate::model::{BinaryOp, ColorFormat, Error, ExportControl, Instruction, UnaryOp, ValueId};
use crate::translate::Translator;

const HALF_MASK: u32 = 0xffff;
const UNORM_STEP: f32 = 1.0 / 65535.0;
const SNORM_STEP: f32 = 1.0 / 32767.0;

impl Translator<'_> {
    /// The colour format of target `index`. The export must be what that format is: whether
    /// it is compressed, and no channel that the target does not take.
    pub(in crate::translate) fn color_format(
        &self,
        instruction: &Instruction,
        control: ExportControl,
    ) -> Result<ColorFormat, Error> {
        let register = self.binary.registers.color_formats;
        let target = control.target;
        let reason = match ColorFormat::of(register, target) {
            None => format!("target {target} has no format in 0x{register:08x}"),
            Some(format) if format.is_compressed() != control.compressed => {
                format!(
                    "{format:?} does not fit compressed = {}",
                    control.compressed
                )
            }
            Some(format) if control.enable & !format.channels() != 0 => {
                format!("{format:?} does not take channels 0x{:x}", control.enable)
            }
            Some(format) => return Ok(format),
        };
        Err(self.error(instruction, FIELD_COLOR_FORMAT, reason))
    }

    /// The two channels in one register of a compressed export that does not hold floats:
    /// normalized ones as floats, integer ones extended to whole words.
    pub(in crate::translate) fn packed_channels(
        &mut self,
        format: ColorFormat,
        packed: ValueId,
    ) -> Result<[ValueId; 2], Error> {
        let shift = self.constant(HALF_BITS)?;
        let signed = matches!(format, ColorFormat::Snorm16 | ColorFormat::Sint16);
        let halves = if signed {
            let low = self.binary(BinaryOp::ShiftLeft, packed, shift)?;
            [
                self.binary(BinaryOp::ShiftRightArithmetic, low, shift)?,
                self.binary(BinaryOp::ShiftRightArithmetic, packed, shift)?,
            ]
        } else {
            let mask = self.constant(HALF_MASK)?;
            [
                self.binary(BinaryOp::And, packed, mask)?,
                self.binary(BinaryOp::ShiftRightLogical, packed, shift)?,
            ]
        };
        let [low, high] = halves;
        Ok(match format {
            ColorFormat::Unorm16 | ColorFormat::Snorm16 => [
                self.normalized(low, signed)?,
                self.normalized(high, signed)?,
            ],
            _ => halves,
        })
    }

    fn normalized(&mut self, half: ValueId, signed: bool) -> Result<ValueId, Error> {
        let (convert, step) = match signed {
            true => (UnaryOp::SignedToFloat, SNORM_STEP),
            false => (UnaryOp::UnsignedToFloat, UNORM_STEP),
        };
        let float = self.unary(convert, half)?;
        let step = self.constant(step.to_bits())?;
        let value = self.binary(BinaryOp::FloatMultiply, float, step)?;
        if !signed {
            return Ok(value);
        }
        // -32768 is -1.0 too.
        let least = self.constant((-1.0_f32).to_bits())?;
        self.binary(BinaryOp::FloatMaximum, value, least)
    }
}
