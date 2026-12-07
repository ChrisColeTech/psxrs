//! A draw's programs as guest memory holds them (`code`), ready to compile.
//!
//! There is no shader object to read here. The program is checked against **the draw's own
//! registers** instead, with `AgcProgram::binary`, which is what checks a program read from a
//! file: wave size, float mode, pass-through stages, pixel inputs, and the number of user words.

use os::GuestAccess;
use shader::gfx10::WaveSize;
use shader::{
    AgcProgram, AgcRegister, AgcShader, AgcSpecials, AgcStage, CompiledShader, Interpolation,
    ShaderBinary, ValueKind,
};

use super::reader::{Reader, address};
use super::{code, refuse};
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::services::gfx10_times::{self, Part};

const PIXEL_WAVE32: u32 = 1 << 15;
const VERTEX_WAVE32: u32 = 1 << 22;
/// The number of parameters, and the wave size.
const IN_CONTROL_BITS: u32 = 0x3f | PIXEL_WAVE32;

/// Where a stage's registers are in the shader bank.
pub(super) struct Place {
    address: usize,
    checksum: usize,
    resources: usize,
    pub(super) user_data: usize,
}

pub(super) const VERTEX: Place = Place {
    address: VERTEX_ADDRESS,
    checksum: VERTEX_CHECKSUM,
    resources: VERTEX_RESOURCES,
    user_data: VERTEX_USER_DATA,
};
pub(super) const PIXEL: Place = Place {
    address: PIXEL_ADDRESS,
    checksum: PIXEL_CHECKSUM,
    resources: PIXEL_RESOURCES,
    user_data: PIXEL_USER_DATA,
};

impl Place {
    /// The program's first instruction; 0 when none is bound.
    pub fn start(&self, reader: Reader<'_>) -> u64 {
        let register = |index| reader.0.shader(self.address + index);
        address(register(0), register(1))
    }

    /// The program's address and hash, as a developer's log names it.
    pub fn named(&self, reader: Reader<'_>) -> String {
        let hash = reader.0.shader(self.checksum);
        format!("{:#x} (hash {hash:08x})", self.start(reader))
    }

    /// Reads the program's code.
    pub fn read(&self, reader: Reader<'_>, memory: &dyn GuestAccess) -> Result<Vec<u8>, Error> {
        let (start, checksum) = (self.start(reader), reader.0.shader(self.checksum));
        if start == 0 {
            return refuse("a draw without one of its programs");
        }
        let read = || code::read(start, checksum, memory);
        gfx10_times::timed(Part::CodeReads, read)
    }

    /// The program with the draw's registers in place of its object's.
    fn program(
        &self,
        reader: Reader<'_>,
        (stage, wave): (AgcStage, WaveSize),
        context: &[usize],
        code: Vec<u8>,
    ) -> Result<AgcProgram, Error> {
        let own = |index: usize| AgcRegister {
            index: index as u32,
            value: reader.0.shader(index),
        };
        let used = |index: usize| -> Result<AgcRegister, Error> {
            let value = reader.get(index)?;
            let index = index as u32;
            Ok(AgcRegister { index, value })
        };
        let config = |index: u32| AgcRegister {
            index,
            value: reader.0.user_config(index as usize),
        };
        let shader = AgcShader {
            stage,
            wave,
            shader_bytes: code.len(),
            context: context
                .iter()
                .map(|index| used(*index))
                .collect::<Result<_, _>>()?,
            shader: vec![own(self.resources), own(self.resources + 1)],
            specials: AgcSpecials {
                geometry_control: config(0x25b),
                stages_enable: used(STAGES)?,
                // Only an object has the next three, and nothing reads them here.
                dispatch_modifier: 0,
                user_data_range: [0; 2],
                draw_modifier: 0,
                output_primitive: used(OUTPUT_PRIMITIVE)?,
                user_vgprs: config(0x262),
            },
            inputs: Vec::new(),
            outputs: Vec::new(),
        };
        Ok(AgcProgram {
            object_offset: 0,
            code_offset: 0,
            shader,
            code,
            hash: reader.0.shader(self.checksum),
        })
    }

    fn binary(&self, reader: Reader<'_>, program: &AgcProgram) -> Result<ShaderBinary, Error> {
        let failed = |error| Error::Shader(format!("program {:08x}: {error}", program.hash));
        let count = program.user_data_count().map_err(failed)?;
        let words = (0..count).map(|index| reader.0.shader(self.user_data + index));
        program.binary(words.collect()).map_err(failed)
    }
}

/// The vertex program. `layers` is how many layers the view of the draw's target has.
pub(super) fn vertex(
    reader: Reader<'_>,
    layers: u32,
    memory: &dyn GuestAccess,
) -> Result<ShaderBinary, Error> {
    // Position 0 has four channels. The second export, if there is one, is the program's.
    let formats = reader.only(POSITION_FORMAT, 0x44, "position exports")?;
    if formats & 0xf != 4 {
        return refuse(format!("position exports of formats {formats:#x}"));
    }
    let wave = match reader.get(STAGES)? & VERTEX_WAVE32 {
        0 => WaveSize::Wave64,
        _ => WaveSize::Wave32,
    };
    let kind = (AgcStage::Geometry, wave);
    let code = VERTEX.read(reader, memory)?;
    let program = VERTEX.program(reader, kind, super::mesh::vertex_context(reader)?, code)?;
    let mut binary = VERTEX.binary(reader, &program)?;
    binary.registers.target_layers = Some(layers);
    Ok(binary)
}

/// The pixel program of a draw that runs one, with its ancillary input's facts (RDNA.md, batch 11).
pub(super) fn pixel(
    reader: Reader<'_>,
    (layers, rectangle_list): (u32, bool),
    memory: &dyn GuestAccess,
) -> Result<ShaderBinary, Error> {
    reader.equals(DEPTH_EXPORT_FORMAT, 0, "a depth export")?;
    // A discard's effect on depth is checked with the program (`stage::pixel`).
    reader.only(SHADER_CONTROL, PIXEL_CONTROL, "what the pixel program does")?;
    let control = reader.only(PIXEL_IN_CONTROL, IN_CONTROL_BITS, "pixel inputs")?;
    let wave = match control & PIXEL_WAVE32 {
        0 => WaveSize::Wave64,
        _ => WaveSize::Wave32,
    };
    let context = [
        INPUT_ENABLE,
        INPUT_ADDRESS,
        BARYCENTRIC_CONTROL,
        COLOR_EXPORT_FORMAT,
    ];
    let code = PIXEL.read(reader, memory)?;
    let program = PIXEL.program(reader, (AgcStage::Pixel, wave), &context, code)?;
    let mut binary = PIXEL.binary(reader, &program)?;
    (binary.registers.target_layers, binary.registers.per_sample) = (Some(layers), Some(false));
    binary.registers.primitive_class = Some(super::points::class(reader, rectangle_list));
    Ok(binary)
}

/// Where pixel input `input` comes from: the vertex program's attribute in the low five bits
/// of `SPI_PS_INPUT_CNTL_n`. `FLAT_SHADE` is taken where the program reads the attribute
/// flat (`v_interp_mov_f32` from P0), which gets the same value either way; anything else
/// asks for something that isn't built.
pub(super) fn input_route(reader: Reader<'_>, program: &CompiledShader, input: u32) -> Option<u32> {
    let control = reader.get(PIXEL_INPUTS + input as usize).ok()?;
    let flat = program.ir.values.iter().any(|value| match value.kind {
        ValueKind::Attribute { index, mode, .. } => {
            u32::from(index) == input && mode == Interpolation::Flat
        }
        _ => false,
    });
    route(control, flat)
}

/// `input_route` for a control word and whether the program reads the input flat.
pub(super) fn route(control: u32, flat: bool) -> Option<u32> {
    let shaded = control & INPUT_FLAT_SHADE != 0;
    let known = control & !(INPUT_OFFSET | INPUT_FLAT_SHADE) == 0;
    (known && (!shaded || flat)).then_some(control & INPUT_OFFSET)
}
