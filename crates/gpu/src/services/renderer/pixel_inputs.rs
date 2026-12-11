//! A pixel program's input locations: `SPI_PS_INPUT_CNTL_i` names the vertex parameter that
//! supplies input `i`, and asks for a default constant or flat shading.
//! reference-matched: shadPS4 `video_core/amdgpu/regs_shader.h:100-106` (the control word's
//! fields), `shader_recompiler/frontend/translate/vector_interpolation.cpp:59-83` (a default
//! is a constant, a flat default is a passthrough).

use super::super::modules::Module;
use crate::constants::registers::{
    DEPTH_BEFORE_SHADER_BIT, DEPTH_SHADER_CONTROL, KILL_ENABLE_BIT, PIXEL_INPUT_CONTROL_0,
    Z_ORDER_EARLY_BIT,
};
use crate::model::{Error, Registers};

/// Whether the DB tests and writes depth and stencil before the pixel program runs (D6,
/// `docs/waves/M7.md` §26): `DEPTH_BEFORE_SHADER`, or an early `Z_ORDER` with no
/// `KILL_ENABLE`, where the hardware does not wait for the program's kills (reference-matched:
/// shadPS4 `backend/spirv/emit_spirv.cpp:441-444`; AnyPS5 `ShaderInputState.cpp:243-249`, as
/// `constants/gfx10_draw.rs` `Z_ORDER`). A pixel it kills keeps the depth it wrote, as there.
pub(super) fn early_tests(registers: &Registers) -> bool {
    let control = registers.get(DEPTH_SHADER_CONTROL);
    let early = control & Z_ORDER_EARLY_BIT != 0 && control & KILL_ENABLE_BIT == 0;
    early || control & DEPTH_BEFORE_SHADER_BIT != 0
}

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
