//! The second position export, when it holds the layer of the target to draw to.

use crate::constants::gfx10::{FIELD_LAYER, LAYER_MASK, POSITION_LAYER};
use crate::model::{BinaryOp, Error, ExportControl, ExportTarget, Instruction, Operation};
use crate::translate::Translator;

/// Only channel z.
const LAYER_CHANNEL: u8 = 0b0100;

impl Translator<'_> {
    /// The colour or depth block holds the layer to the target view's last one, so a view
    /// with one layer is always drawn to there, and the module then needs no `Layer` output
    /// (or the device feature it takes).
    pub(in crate::translate) fn layer(
        &mut self,
        instruction: &Instruction,
        control: ExportControl,
    ) -> Result<(), Error> {
        let registers = &self.binary.registers;
        let (meaning, layers) = (registers.position_control, registers.target_layers);
        if meaning != POSITION_LAYER || control.enable != LAYER_CHANNEL || control.compressed {
            let reason = format!(
                "position export 1 with channels 0x{:x} and PA_CL_VS_OUT_CNTL 0x{meaning:08x} \
                 has no rule",
                control.enable
            );
            return Err(self.error(instruction, FIELD_LAYER, reason));
        }
        let last = match layers.and_then(|layers| layers.checked_sub(1)) {
            Some(0) => return Ok(()),
            Some(last) => self.constant(last)?,
            None => {
                let reason = "the number of layers in the draw's target was not supplied";
                return Err(self.error(instruction, FIELD_LAYER, reason));
            }
        };
        let exported = self.read(instruction, instruction.sources[2])?;
        let layer = self.with(BinaryOp::And, exported, LAYER_MASK)?;
        let layer = self.binary(BinaryOp::UnsignedMinimum, layer, last)?;
        let lane = self.lane()?;
        let guard = (self.known(lane) != Some(true)).then_some(lane);
        self.program.block.push(Operation::Export {
            target: ExportTarget::Layer,
            values: [Some(layer), None, None, None],
            guard,
        });
        Ok(())
    }
}
