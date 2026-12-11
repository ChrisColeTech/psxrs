use super::Translator;
use super::gfx10::Carried;
use crate::constants::gfx10::EXPORT_PRIMITIVE;
use crate::constants::{
    EXPORT_DEPTH, EXPORT_NULL, EXPORT_PARAMETER_FIRST, EXPORT_PARAMETER_LAST,
    EXPORT_POSITION_FIRST, EXPORT_POSITION_LAST, EXPORT_RENDER_TARGET_LAST, FIELD_EXPORT,
    FIELD_FLAGS, HALF_BITS,
};
use crate::model::{
    BinaryOp, ColorFormat, Control, Error, ExportTarget, Generation, Instruction, Operation,
    ShaderStage, UnaryOp, ValueId,
};

fn target(number: u8) -> Option<ExportTarget> {
    Some(match number {
        0..=EXPORT_RENDER_TARGET_LAST => ExportTarget::RenderTarget(number),
        EXPORT_DEPTH => ExportTarget::Depth,
        EXPORT_NULL => ExportTarget::Null,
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
    /// A compressed export carries four 16-bit values in two registers, usually floats that
    /// `v_cvt_pkrtz_f16_f32` wrote. A channel's value is what the target receives.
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
            // Either enable bit of a pair turns on the whole register, low half first.
            let shift = self.constant(HALF_BITS)?;
            let high = self.binary(BinaryOp::ShiftRightLogical, packed, shift)?;
            for (half, word) in [packed, high].into_iter().enumerate() {
                values[2 * pair + half] = Some(self.unary(UnaryOp::HalfToFloat, word)?);
            }
        }
        Ok(values)
    }

    pub(super) fn export(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Control::Export(mut control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        self.check_effect(instruction)?;
        // gfx10's depth and null exports carry what the program's registers say.
        if self.binary.generation == Generation::Gfx10 {
            match self.special_export(instruction, control)? {
                // No channel: what is written below is only the flags'.
                Some(Carried::Flags) => {
                    (control.enable, control.compressed) = (0, false);
                    control.target = EXPORT_DEPTH;
                }
                Some(Carried::Channels(enable)) => control.enable = enable,
                None => {}
            }
        }
        let mesh = self.binary.stage == ShaderStage::Mesh;
        let primitive =
            (mesh && control.target == EXPORT_PRIMITIVE).then_some(ExportTarget::Primitive);
        let target = primitive
            .or_else(|| target(control.target))
            .ok_or_else(|| {
                let reason = match control.target {
                    EXPORT_PRIMITIVE => "a primitive export outside a mesh program".into(),
                    other => format!("target {other} is not translated"),
                };
                self.error(instruction, FIELD_EXPORT, reason)
            })?;
        if (self.binary.generation, target) == (Generation::Gfx10, ExportTarget::Position(1)) {
            return self.layer(instruction, control);
        }
        // `exp null` writes nothing (the ISA's null target); its flags are carried by the
        // instruction alone, and a gfx10 one was already turned into a depth export above.
        if target == ExportTarget::Null {
            return Ok(());
        }
        // A gfx7 compressed export holds 16-bit floats, unless the draw's
        // `SPI_SHADER_COL_FORMAT` says integers: normalized ones (`v_cvt_pknorm_*` packed
        // them: First Light's G-buffer normals) or plain ones (`v_cvt_pk_*`), which an
        // integer target takes as they are (`backend/spirv/interface.rs`).
        let format = match (self.binary.generation, target) {
            (Generation::Gfx10, ExportTarget::RenderTarget(_)) if control.enable != 0 => {
                self.color_format(instruction, control)?
            }
            (Generation::Gfx7, ExportTarget::RenderTarget(index)) => {
                let format = ColorFormat::of(self.binary.registers.color_formats, index);
                let integers = format.filter(|it| it.is_compressed());
                integers.unwrap_or(ColorFormat::Float16)
            }
            _ => ColorFormat::Float16,
        };
        let mut values = if control.compressed {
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
        // A gfx7 target the device draws in another channel order takes its channels moved.
        if let (Generation::Gfx7, ExportTarget::RenderTarget(slot)) =
            (self.binary.generation, target)
        {
            let order = self.binary.registers.color_orders[usize::from(slot)];
            values = order.map(|channel| values[usize::from(channel & 3)]);
        }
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
