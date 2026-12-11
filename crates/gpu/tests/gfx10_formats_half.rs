//! The D16 `buffer_load_format_*` in every format with a rule, translated and run on the
//! device, against the interpreter of `crates/shader`'s tests: two 16-bit channels to a
//! register, and the half of a register a lone channel leaves alone. The load is in a pixel
//! program, whose exports hold a register's exact bits. Opt-in: `PSXRS_VULKAN=1`.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_bindings.rs"]
mod gfx10_bindings;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx10_bindings::{Memory, Vertices, bindings};
use gfx10_device::{COVER, Device, Draw, enabled};
use gfx10_support::compare::Program;
use gfx10_support::interpreter::layout;
use gfx10_support::world::World;
use gpu::model;
use shader::{CompiledShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, fetch_plan};

/// `SPI_PS_INPUT_ENA`: the weights (v0, v1), then position x and y (v2, v3). The export is
/// 16-bit unsigned integers.
const INPUTS: u32 = 0x302;
const UINT_16: u32 = 7;
/// v5 = the pixel's row * 256 + its column.
const INDEX: [u32; 4] = [
    0x7e08_0f03, // v_cvt_u32_f32 v4, v3
    0x7e0a_0f02, // v_cvt_u32_f32 v5, v2
    0xd746_0005, // v_lshl_add_u32 v5, v4, 8, v5
    0x0415_1104,
];
/// v_mov_b32 v6 and v7 to 0x12345678: what a lone channel's register held.
const PRESET_V6: [u32; 2] = [0x7e0c_02ff, 0x1234_5678];
const PRESET_V7: [u32; 2] = [0x7e0e_02ff, 0x1234_5678];
/// buffer_load_format_d16_xyzw v[6:7], _xy v6, _xyz v[6:7], _hi_x v6, each from v5, s[0:3], s4
/// idxen.
const XYZW: [u32; 2] = [0xe20c_2000, 0x0400_0605];
const XY: [u32; 2] = [0xe204_2000, 0x0400_0605];
const XYZ: [u32; 2] = [0xe208_2000, 0x0400_0605];
const HI_X: [u32; 2] = [0xe098_2000, 0x0400_0605];
/// v_mov_b32 v3, v6 (or v7).
const TAKE: u32 = 0x7e06_0306;
/// exp mrt0, v3, v3, v3, v3 done compr vm; s_endpgm
const EXPORT: [u32; 3] = [0xf800_1c0f, 0x0000_0303, 0xbf81_0000];
const SIDE: u32 = 256;

/// The elements: not a whole dword, with a stride of two bytes, so each starts at another
/// byte. They count up.
const ADDRESS: u64 = 0x7_0000_0103;
const STRIDE: u32 = 2;
const SCALAR: u32 = 4;
/// Every index after this is out of range.
const RECORDS: u32 = SIDE * SIDE - 100;

/// A load with what comes before it, and the registers to take.
struct Form {
    before: &'static [u32],
    load: [u32; 2],
    registers: u32,
}

const FORMS: [Form; 4] = [
    Form {
        before: &[],
        load: XYZW,
        registers: 2,
    },
    Form {
        before: &[],
        load: XY,
        registers: 1,
    },
    Form {
        before: &PRESET_V7,
        load: XYZ,
        registers: 2,
    },
    Form {
        before: &PRESET_V6,
        load: HI_X,
        registers: 1,
    },
];

fn binary(stage: ShaderStage, words: &[u32], user: usize) -> ShaderBinary {
    let mut registers = ShaderRegisters::graphics(vec![0; user], INPUTS);
    registers.color_formats = UINT_16;
    ShaderBinary {
        generation: Generation::Gfx10,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

fn pixel_program(form: &Form, register: u32) -> ShaderBinary {
    let words = [
        &INDEX[..],
        form.before,
        &form.load,
        &[TAKE + register],
        &EXPORT,
    ]
    .concat();
    binary(ShaderStage::Pixel, &words, 5)
}

/// The elements' bytes, in the test's memory and in the interpreter's.
fn elements(world: &mut World) -> Memory {
    let first = ADDRESS + u64::from(SCALAR);
    let count = SIDE * SIDE + 16;
    let bytes: Vec<u8> = (0..count)
        .flat_map(|value| (value as u16).to_le_bytes())
        .collect();
    let mut memory = Memory::default();
    memory.put(first, &bytes);
    let start = first & !3;
    let stored = memory.bytes(start, 2 * count + 4);
    let words = stored.as_chunks::<4>().0.iter();
    let words = words.map(|word| u32::from_le_bytes(*word));
    world.set.extend((start..).step_by(4).zip(words));
    memory
}

/// Draws one register and returns how many of its pixels differ from the interpreter's.
fn differing(
    (device, cover): (&mut Device, &CompiledShader),
    (memory, world): (&Memory, &mut World),
    (form, register): (&Form, u32),
    size: (u32, u32),
) -> usize {
    let binary = pixel_program(form, register);
    let plan = fetch_plan(&binary).expect("a plan");
    let load = Vertices { plan, binary };
    let (buffers, pixel) = load.compile(memory, &world.user_data);
    let mut program = load.binary.clone();
    program.registers.buffer_shapes = vec![buffers[0].shape];
    let program = Program::new(program);
    let data = (memory, &world.user_data[..]);
    let pixel_bindings = bindings(&pixel, &buffers, data, &(0..=0), &(0..=0));
    let texels = device.draw(Draw {
        vertex: cover,
        vertex_bindings: Vec::new(),
        pixel: &pixel,
        pixel_bindings,
        format: Format::R16G16_UINT,
        size,
        topology: PrimitiveTopology::TRIANGLE_LIST,
        vertices: (0, 3),
        indices: &[],
    });
    let mut differing = 0;
    for (index, found) in (0..).zip(texels) {
        world.position[0] = (index % size.0) as f32 + 0.5;
        world.position[1] = (index / size.0) as f32 + 0.5;
        let expected = program.interpreted(world, false)[0];
        if expected != found {
            differing += 1;
            if differing <= 2 {
                println!("  register {register}, pixel {index}: {expected:08x}, not {found:08x}");
            }
        }
    }
    differing
}

/// Whether a format's D16 load has a rule (`translate/gfx10/formatted_half.rs`).
fn has_rule(widths: &[u32], number: &str) -> bool {
    let widest = widths.iter().copied().max().expect("a width");
    match number {
        "UINT" | "SINT" => true,
        "FLOAT" => widest < 32,
        _ => widest <= 11,
    }
}

#[test]
fn every_d16_format_gives_the_interpreters_bits_on_the_device() {
    if !enabled() {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let mut device = Device::create();
    println!("{}", device.name);
    let cover = binary(ShaderStage::Vertex, &COVER, 0);
    let cover = shader::compile(&cover).expect("the vertex program");
    let mut world = World::new(0, 0);
    let memory = elements(&mut world);
    let (mut formats, mut wrong) = (0, Vec::new());
    for format in 1..128 {
        let Some((widths, number)) = layout(format) else {
            continue;
        };
        if !has_rule(&widths, number) {
            continue;
        }
        formats += 1;
        let word = 1 << 28 | format << 12 | 0xfac;
        let high = (ADDRESS >> 32) as u32 | STRIDE << 16;
        world.user_data = vec![ADDRESS as u32, high, RECORDS, word, SCALAR];
        let mut differ = 0;
        for form in &FORMS {
            for register in 0..form.registers {
                // The first register takes every element and the indices out of range.
                let size = if register == 0 {
                    (SIDE, SIDE)
                } else {
                    (SIDE, 16)
                };
                let scene = (&memory, &mut world);
                differ += differing((&mut device, &cover), scene, (form, register), size);
            }
        }
        if differ != 0 {
            wrong.push((format, differ));
            println!("{format} ({widths:?} {number}): {differ} wrong");
        }
    }
    println!("{formats} formats: {} wrong", wrong.len());
    assert!(formats > 40, "{formats}");
    assert!(wrong.is_empty(), "{wrong:?}");
}
