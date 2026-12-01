use super::Translator;
use crate::constants::{
    EXPORT_DEPTH, EXPORT_PARAMETER_FIRST, EXPORT_PARAMETER_LAST, EXPORT_POSITION_FIRST,
    EXPORT_POSITION_LAST, EXPORT_RENDER_TARGET_LAST, FIELD_EXPORT, FIELD_FLAGS, HALF_BITS,
};
use crate::model::{
    BinaryOp, ColorFormat, Control, Error, ExportTarget, Generation, Instruction, Operation,
    ShaderStage, UnaryOp, ValueId, ValueKind,
};

fn target(number: u8) -> Option<ExportTarget> {
    Some(match number {
        0..=EXPORT_RENDER_TARGET_LAST => ExportTarget::RenderTarget(number),
        EXPORT_DEPTH => ExportTarget::Depth,
        EXPORT_POSITION_FIRST..=EXPORT_POSITION_LAST => {
            ExportTarget::Position(number - EXPORT_POSITION_FIRST)
        }
        EXPORT_PARAMETER_FIRST..=EXPORT_PARAMETER_LAST => {
            ExportTarget::Parameter(number - EXPORT_PARAMETER_FIRST)
        }
        _ => return None,
    })
}

impl Translator<'_> {
    /// A compressed export carries four 16-bit floats in two registers, each written by
    /// `v_cvt_pkrtz_f16_f32`. The channel value is the packed float as the target receives
    /// it: the original float after its trip through 16 bits.
    fn compressed(
        &mut self,
        instruction: &Instruction,
        enable: u8,
        format: ColorFormat,
    ) -> Result<[Option<ValueId>; 4], Error> {
        let mut values = [None; 4];
        for pair in 0..2 {
            if enable & (0b11 << (2 * pair)) == 0 {
                continue;
            }
            let packed = self.read(instruction, instruction.sources[pair])?;
            if format != ColorFormat::Float16 {
                let [low, high] = self.packed_channels(format, packed)?;
                (values[2 * pair], values[2 * pair + 1]) = (Some(low), Some(high));
                continue;
            }
            // A register written while the lane might be off holds a select; the export
            // runs under the same predicate, so the written arm is the one it sees.
            let mut kind = self.program.value(packed)?.kind.clone();
            while let ValueKind::Select { if_true, .. } = kind {
                kind = self.program.value(if_true)?.kind.clone();
            }
            // Either enable bit of a pair turns on the whole register, both halves.
            let halves = if let ValueKind::Binary {
                op: BinaryOp::PackHalf,
                left,
                right,
            } = kind
            {
                [
                    self.unary(UnaryOp::QuantizeHalf, left)?,
                    self.unary(UnaryOp::QuantizeHalf, right)?,
                ]
            } else {
                // Any other word is two 16-bit floats as they are, low half first.
                let shift = self.constant(HALF_BITS)?;
                let high = self.binary(BinaryOp::ShiftRightLogical, packed, shift)?;
                [
                    self.unary(UnaryOp::HalfToFloat, packed)?,
                    self.unary(UnaryOp::HalfToFloat, high)?,
                ]
            };
            for (half, float) in halves.into_iter().enumerate() {
                values[2 * pair + half] = Some(float);
            }
        }
        Ok(values)
    }

    pub(super) fn export(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Control::Export(control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        let target = target(control.target).ok_or_else(|| {
            let reason = format!("target {} is not translated", control.target);
            self.error(instruction, FIELD_EXPORT, reason)
        })?;
        if (self.binary.generation, target) == (Generation::Gfx10, ExportTarget::Position(1)) {
            return self.layer(instruction, control);
        }
        // A gfx7 compressed export holds 16-bit floats in every program seen.
        let format = match (self.binary.generation, target) {
            (Generation::Gfx10, ExportTarget::RenderTarget(_)) if control.enable != 0 => {
                self.color_format(instruction, control)?
            }
            _ => ColorFormat::Float16,
        };
        let values = if control.compressed {
            if !matches!(target, ExportTarget::RenderTarget(_)) {
                let reason = "a compressed export to something other than a render target";
                return Err(self.error(instruction, FIELD_FLAGS, reason));
            }
            self.compressed(instruction, control.enable, format)?
        } else {
            let mut values = [None; 4];
            for (index, value) in values.iter_mut().enumerate() {
                if control.enable & (1 << index) != 0 {
                    *value = Some(self.read(instruction, instruction.sources[index])?);
                }
            }
            values
        };
        let lane = self.lane()?;
        let mut guard = (self.known(lane) != Some(true)).then_some(lane);
        // The valid mask tells the hardware which pixels the export covers: a pixel whose
        // lane reaches the export out of EXEC is discarded. A lane that is not here (it
        // ended at an earlier `s_endpgm`, or took the other arm) is not this export's to
        // discard: a kill tail discards the lanes that branched to it and no others.
        if self.binary.stage == ShaderStage::Pixel && control.valid_mask {
            let exec = self.in_exec()?;
            let elsewhere = self.not(self.active)?;
            let unless = self.or(elsewhere, exec)?;
            if self.known(unless) != Some(true) {
                self.program.block.push(Operation::Discard { unless });
                // The lanes left here are in EXEC; only a lane elsewhere skips the export.
                guard = (self.known(self.active) != Some(true)).then_some(self.active);
            }
        }
        // An export with no channel enabled only carries its flags.
        if control.enable != 0 {
            self.program.block.push(Operation::Export {
                target,
                values,
                guard,
            });
        }
        Ok(())
    }
}
