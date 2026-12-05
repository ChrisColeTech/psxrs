//! Typed buffer loads (MTBUF): the operation's own record (`translate/gfx10/typed_buffer.rs`),
//! data in the destination, then the address register, the V# and the scalar offset. The
//! record's `data_format` holds the unified format: gfx10 has one 7-bit field where gfx7 has a
//! data and a number format. `glc`, `slc` and `dlc` are cache policy for a load.

use super::{no_rule, own_record};
use crate::model::gfx10;
use crate::model::{BufferControl, Control, Error, Instruction};

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let gfx10::Control::Buffer(control) = instruction.control else {
        return Err(no_rule(instruction));
    };
    let mut lowered = own_record(instruction)?;
    lowered.control = Control::Buffer(BufferControl {
        offset: control.offset,
        offset_enable: control.offset_enable,
        index_enable: control.index_enable,
        globally_coherent: control.globally_coherent,
        system_coherent: control.system_coherent,
        data_format: control.format,
        ..BufferControl::default()
    });
    Ok(lowered)
}
