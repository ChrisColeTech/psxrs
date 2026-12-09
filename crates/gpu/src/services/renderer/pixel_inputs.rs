//! A pixel program's input locations: `SPI_PS_INPUT_CNTL_i` names the vertex parameter that
//! supplies input `i`, and asks for a default constant or flat shading.
//! reference-matched: shadPS4 `video_core/amdgpu/regs_shader.h:100-106` (the control word's
//! fields), `shader_recompiler/frontend/translate/vector_interpolation.cpp:59-83` (a default
//! is a constant, a flat default is a passthrough).

use super::super::modules::Module;
use crate::constants::registers::PIXEL_INPUT_CONTROL_0;
use crate::model::{Error, Registers};

/// Where input `input` comes from: the vertex parameter its control names, or none when the
/// draw asks for a default constant with interpolation (not built; refused by name).
pub(super) fn route<'a>(
    registers: &'a Registers,
    module: &Module,
) -> Result<impl Fn(u32) -> Option<u32> + 'a, Error> {
    for input in &module.inputs {
        let control = registers.get(PIXEL_INPUT_CONTROL_0 + *input);
        // Bit 5 asks for a default and bit 10 for flat shading. A flat default is a
        // passthrough of the parameter; a default with interpolation is that constant.
        if control & 1 << 5 != 0 && control & 1 << 10 == 0 {
            let text = format!(
                "pixel input {input}: a default value in control {control:#x} is not built"
            );
            return Err(Error::Unsupported(text));
        }
    }
    Ok(move |input: u32| {
        let control = registers.get(PIXEL_INPUT_CONTROL_0 + input);
        Some(control & 0x1f)
    })
}
