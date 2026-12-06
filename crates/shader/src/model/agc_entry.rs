//! What a PS5 program's own register tables say about its start: how much user data it takes
//! and which inputs the hardware loads. A register value the rules do not cover is refused.

use super::agc_mesh;
use super::gfx10::WaveSize;
use super::{
    AgcProgram, AgcRegister, AgcStage, DispatchEntry, Error, Generation, ShaderBinary,
    ShaderRegisters, ShaderStage,
};
use crate::constants::agc::*;
use crate::constants::{ERROR_WAVE_SIZE, FIELD_COMPUTE_RESOURCES};

fn refuse(field: &'static str, reason: impl Into<String>) -> Error {
    Error::decode(Generation::Gfx10, 0, field, reason)
}

fn value(table: &[AgcRegister], index: u32, field: &'static str) -> Result<u32, Error> {
    table
        .iter()
        .find(|register| register.index == index)
        .map(|register| register.value)
        .ok_or_else(|| refuse(field, format!("no register 0x{index:x}")))
}

/// The float mode every rule assumes: round to nearest even, the clamp turns NaN into 0, and
/// no IEEE handling of signalling NaN. 32-bit denormals are flushed by the hardware; the
/// modules do not ask for that (docs/waves/RDNA.md, "Not proven").
fn check_float_mode(resources: u32) -> Result<(), Error> {
    let mode = resources & FLOAT_MODE_BITS;
    if mode == FLOAT_MODE {
        return Ok(());
    }
    let text = format!("0x{mode:08x} in the resource register, not 0x{FLOAT_MODE:08x}");
    Err(refuse("float mode", text))
}

fn check_geometry(stages: u32, resources: u32) -> Result<(), Error> {
    if stages != STAGES_PASS_THROUGH {
        let text = format!("0x{stages:x}, not the pass-through 0x{STAGES_PASS_THROUGH:x}");
        return Err(refuse("VGT_SHADER_STAGES_EN", text));
    }
    let loaded = resources >> VERTEX_INPUTS_SHIFT & VERTEX_INPUTS_MASK;
    if loaded != VERTEX_INPUTS_ALL {
        let text = format!("{loaded}: the instance index is only loaded by {VERTEX_INPUTS_ALL}");
        return Err(refuse("ES_VGPR_COMP_CNT", text));
    }
    Ok(())
}

impl AgcProgram {
    /// The program ready to compile, with the user data a draw gives it. The number of words
    /// must be what the program declares.
    pub fn binary(&self, user_sgprs: Vec<u32>) -> Result<ShaderBinary, Error> {
        let shader = &self.shader;
        // A vertex program's primitive prologue is only read for waves of 64.
        if shader.wave != WaveSize::Wave64 && shader.stage == AgcStage::Geometry {
            return Err(Error::InvalidMetadata(ERROR_WAVE_SIZE));
        }
        let expected = self.user_data_count()?;
        if user_sgprs.len() != expected {
            let text = format!("{} words, the program takes {expected}", user_sgprs.len());
            return Err(refuse("user data", text));
        }
        let context = |index, field| value(&shader.context, index, field);
        let own = |index, field| value(&shader.shader, index, field);
        let mut registers = ShaderRegisters::compute(user_sgprs);
        registers.wave_size = shader.wave.lanes();
        let stage = match shader.stage {
            AgcStage::Compute => {
                let size = |axis| own(COMPUTE_GROUP_SIZE + axis, "COMPUTE_NUM_THREAD");
                registers.workgroup_size = [size(0)?, size(1)?, size(2)?];
                check_float_mode(own(COMPUTE_RESOURCES, "COMPUTE_PGM_RSRC1")?)?;
                let resources = own(COMPUTE_RESOURCES + 1, FIELD_COMPUTE_RESOURCES)?;
                registers.dispatch = Some(DispatchEntry {
                    ends_inside_group: shader.specials.dispatch_modifier
                        & DISPATCH_THREAD_DIMENSIONS
                        != 0,
                    ..DispatchEntry::of(Generation::Gfx10, resources)?
                });
                ShaderStage::Compute
            }
            AgcStage::Pixel => {
                check_float_mode(own(PIXEL_RESOURCES, "SPI_SHADER_PGM_RSRC1_PS")?)?;
                let enable = context(PIXEL_INPUT_ENABLE, "SPI_PS_INPUT_ENA")?;
                let address = context(PIXEL_INPUT_ADDRESS, "SPI_PS_INPUT_ADDR")?;
                if enable != address {
                    let text = format!("0x{enable:x} differs from SPI_PS_INPUT_ADDR 0x{address:x}");
                    return Err(refuse("SPI_PS_INPUT_ENA", text));
                }
                let barycentric = context(PIXEL_BARYCENTRIC_CONTROL, "SPI_BARYC_CNTL")?;
                if barycentric & !FRONT_FACE_ALL_BITS != 0 {
                    let text = format!("0x{barycentric:x}: only pixel centers are translated");
                    return Err(refuse("SPI_BARYC_CNTL", text));
                }
                registers.ps_input_enable = enable;
                registers.color_formats = context(PIXEL_COLOR_FORMATS, "SPI_SHADER_COL_FORMAT")?;
                let z_format = context(PIXEL_Z_FORMAT, "SPI_SHADER_Z_FORMAT");
                let depth_control = context(PIXEL_DEPTH_CONTROL, "DB_SHADER_CONTROL");
                registers.depth_export = z_format.ok().zip(depth_control.ok());
                ShaderStage::Pixel
            }
            AgcStage::Geometry => {
                check_float_mode(own(GEOMETRY_RESOURCES, "SPI_SHADER_PGM_RSRC1_GS")?)?;
                let resources = own(GEOMETRY_RESOURCES + 1, "SPI_SHADER_PGM_RSRC2_GS")?;
                if shader.specials.stages_enable.value == STAGES_FAST_LAUNCH {
                    let (mesh, entry) = agc_mesh::shape(shader, resources, registers.wave_size)?;
                    registers.workgroup_size = [mesh.threads, 1, 1];
                    (registers.mesh, registers.dispatch) = (Some(mesh), Some(entry));
                    return Ok(self.with_stage(ShaderStage::Mesh, registers));
                }
                check_geometry(shader.specials.stages_enable.value, resources)?;
                registers.position_control =
                    context(GEOMETRY_POSITION_CONTROL, "PA_CL_VS_OUT_CNTL")?;
                ShaderStage::Vertex
            }
        };
        Ok(self.with_stage(stage, registers))
    }

    fn with_stage(&self, stage: ShaderStage, registers: ShaderRegisters) -> ShaderBinary {
        ShaderBinary {
            generation: Generation::Gfx10,
            stage,
            code: self.code.clone(),
            registers,
        }
    }

    /// How many user-data words the program takes. The count's sixth bit is apart from the
    /// others, and compute has none.
    pub fn user_data_count(&self) -> Result<usize, Error> {
        let (index, field) = match self.shader.stage {
            AgcStage::Compute => (COMPUTE_RESOURCES + 1, "COMPUTE_PGM_RSRC2"),
            AgcStage::Pixel => (PIXEL_RESOURCES + 1, "SPI_SHADER_PGM_RSRC2_PS"),
            AgcStage::Geometry => (GEOMETRY_RESOURCES + 1, "SPI_SHADER_PGM_RSRC2_GS"),
        };
        let resources = value(&self.shader.shader, index, field)?;
        let low = resources >> USER_COUNT_SHIFT & USER_COUNT_MASK;
        let high = match self.shader.stage {
            AgcStage::Compute => 0,
            _ => resources >> USER_COUNT_HIGH_SHIFT & 1,
        };
        Ok((low | high << USER_COUNT_MASK.count_ones()) as usize)
    }
}
