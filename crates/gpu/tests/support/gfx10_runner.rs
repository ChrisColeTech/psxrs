//! Draws one operation's program over the edge inputs, a pixel each, and pairs every result
//! with what the interpreter gives. The test that uses this also declares `gfx10_device`,
//! `gfx10_outcome` and `gfx10_support`.

use ash::vk::{Format, PrimitiveTopology};
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use crate::gfx10_device::{COVER, Device, Draw, enabled, user_words};
use crate::gfx10_outcome::Outcome;
use crate::gfx10_support::compare::Program;
use crate::gfx10_support::operations::{Case, EDGES, PREPARE, inputs};

/// `SPI_PS_INPUT_ENA`: the weights (v0, v1), then position x and y (v2, v3).
const INPUTS: u32 = 0x302;
/// `SPI_SHADER_COL_FORMAT`: 16-bit floats, and 16-bit unsigned integers.
pub const FLOAT_16: u32 = 4;
pub const UINT_16: u32 = 7;
/// exp mrt0, v3, v3, v3, v3 done compr vm; s_endpgm
pub const EXPORT: [u32; 3] = [0xf800_1c0f, 0x0000_0303, 0xbf81_0000];
/// How many inputs a scalar operation is drawn with, one draw each: every 31st.
const SCALAR_STEP: usize = 31;

/// Sets v0, v1 and v2 to the edges whose numbers are the pixel's row, its column, and
/// (row + column) & 31, as `inputs` has them, and v3 to v2.
pub fn pick_inputs() -> Vec<u32> {
    let mut words = vec![
        0x7e08_0f03, // v_cvt_u32_f32 v4, v3
        0x7e0a_0f02, // v_cvt_u32_f32 v5, v2
        0x4a0c_0b04, // v_add_nc_u32 v6, v4, v5
        0x360c_0c9f, // v_and_b32 v6, 31, v6
        0x7e00_0280, // v_mov_b32 v0, 0, then v1 and v2
        0x7e02_0280,
        0x7e04_0280,
    ];
    for (number, edge) in EDGES.iter().enumerate() {
        // The inline integer `number`.
        let number = 128 + number as u32;
        words.extend([
            0x7e0e_02ff, // v_mov_b32 v7, edge
            *edge,
            0x7d84_0800 | number, // v_cmp_eq_u32 vcc, number, v4
            0x0200_0f00,          // v_cndmask_b32 v0, v0, v7, vcc
            0x7d84_0a00 | number, // the same for v5 and v1
            0x0202_0f01,
            0x7d84_0c00 | number, // and for v6 and v2
            0x0204_0f02,
        ]);
    }
    words.push(0x7e06_0302); // v_mov_b32 v3, v2
    words
}

pub fn binary(stage: ShaderStage, words: &[u32], user: usize, formats: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::graphics(vec![0; user], INPUTS);
    registers.color_formats = formats;
    ShaderBinary {
        generation: Generation::Gfx10,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

pub struct Runner {
    device: Device,
    cover: shader::CompiledShader,
}

impl Runner {
    pub fn draw(&mut self, program: &Program, user: &[u32], format: Format, side: u32) -> Vec<u32> {
        let pixel = &program.compiled;
        self.device.draw(Draw {
            vertex: &self.cover,
            vertex_bindings: Vec::new(),
            pixel,
            pixel_bindings: user_words(pixel, user),
            format,
            size: (side, side),
            topology: PrimitiveTopology::TRIANGLE_LIST,
            vertices: (0, 3),
            indices: &[],
        })
    }

    /// Every input with its results.
    pub fn run(&mut self, case: &Case) -> Vec<Outcome> {
        let format = Format::R16G16_UINT;
        // The same operation on inputs from user data, which the interpreter runs.
        let words = [&PREPARE[..], case.words, &EXPORT].concat();
        let direct = Program::new(binary(ShaderStage::Pixel, &words, 3, UINT_16));
        if case.scalar {
            let draws = inputs().step_by(SCALAR_STEP).map(|input| {
                let drawn = self.draw(&direct, &input, format, 1)[0];
                Outcome::new(&direct, input, drawn)
            });
            return draws.collect();
        }
        let words = [&pick_inputs()[..], case.words, &EXPORT].concat();
        let program = Program::new(binary(ShaderStage::Pixel, &words, 3, UINT_16));
        let texels = self.draw(&program, &[0; 3], format, EDGES.len() as u32);
        let found = inputs().zip(texels);
        let compared = found.map(|(input, drawn)| Outcome::new(&direct, input, drawn));
        compared.collect()
    }
}

pub fn runner() -> Option<Runner> {
    if !enabled() {
        println!("skipped: set PSXRS_VULKAN=1");
        return None;
    }
    let cover = binary(ShaderStage::Vertex, &COVER, 0, 0);
    let runner = Runner {
        device: Device::create(),
        cover: shader::compile(&cover).expect("the vertex program"),
    };
    println!("{}", runner.device.name);
    Some(runner)
}
