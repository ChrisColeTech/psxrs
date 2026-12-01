//! `buffer_load_format_xyzw` in every format, translated and run on physical device 1, against
//! the interpreter of `crates/shader`'s tests. Opt-in: `PSXRS_VULKAN=1`. The load is in a pixel
//! program, whose exports hold a register's exact bits. `llvm-mc -mcpu=gfx1013` assembled the
//! words.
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
use gfx10_support::world::{World, same};
use gpu::model;
use shader::{CompiledShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, fetch_plan};

/// `SPI_PS_INPUT_ENA`: the weights (v0, v1), then position x and y (v2, v3). The export is
/// 16-bit unsigned integers.
const INPUTS: u32 = 0x302;
const UINT_16: u32 = 7;
/// v5 = the pixel's row * 256 + its column; then
/// buffer_load_format_xyzw v[6:9], v5, s[0:3], s4 idxen.
const LOAD: [u32; 6] = [
    0x7e08_0f03, // v_cvt_u32_f32 v4, v3
    0x7e0a_0f02, // v_cvt_u32_f32 v5, v2
    0xd746_0005, // v_lshl_add_u32 v5, v4, 8, v5
    0x0415_1104,
    0xe00c_2000,
    0x0400_0605,
];
/// v_mov_b32 v3, v6, and one more for each channel after the first.
const TAKE: u32 = 0x7e06_0306;
/// exp mrt0, v3, v3, v3, v3 done compr vm; s_endpgm
const EXPORT: [u32; 3] = [0xf800_1c0f, 0x0000_0303, 0xbf81_0000];
const SIDE: u32 = 256;

/// Where the elements are: not a whole dword, and neither is their stride of two bytes, so
/// each one starts at another byte. They count up, so every value of every component of up
/// to 16 bits that starts an element occurs.
const ADDRESS: u64 = 0x7_0000_0103;
const STRIDE: u32 = 2;
const SCALAR: u32 = 4;
/// Every index after this is out of range.
const RECORDS: u32 = SIDE * SIDE - 100;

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

fn pixel_program(channel: u32) -> ShaderBinary {
    let words = [&LOAD[..], &[TAKE + channel], &EXPORT].concat();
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

/// Draws one channel and returns how many of its pixels differ from the interpreter's.
fn differing(
    (device, cover): (&mut Device, &CompiledShader),
    (memory, world): (&Memory, &mut World),
    (channel, floats): (u32, bool),
    size: (u32, u32),
) -> usize {
    let binary = pixel_program(channel);
    let plan = fetch_plan(&binary).expect("a plan");
    let load = Vertices { plan, binary };
    let (buffers, pixel) = load.compile(memory, &world.user_data);
    let mut program = load.binary.clone();
    program.registers.buffer_shapes = vec![buffers[0].shape];
    let program = Program::new(program);
    // The index is more than an input, so the draw has to allow for any of them.
    assert_eq!(buffers[0].index, None);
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
        // Only a float can be a NaN, and then any one is as good as another.
        let equal = if floats {
            same(expected, found)
        } else {
            expected == found
        };
        if !equal {
            differing += 1;
            if differing <= 2 {
                println!("  channel {channel}, pixel {index}: {expected:08x}, not {found:08x}");
            }
        }
    }
    differing
}

#[test]
fn every_format_gives_the_interpreters_bits_on_the_device() {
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
        formats += 1;
        // Check 1 is the index alone; the selects are x to w.
        let word = 1 << 28 | format << 12 | 0xfac;
        let high = (ADDRESS >> 32) as u32 | STRIDE << 16;
        world.user_data = vec![ADDRESS as u32, high, RECORDS, word, SCALAR];
        let mut differ = 0;
        for channel in 0..4 {
            // Channel 0 takes every element and the indices out of range, the others a part.
            let size = if channel == 0 {
                (SIDE, SIDE)
            } else {
                (SIDE, 16)
            };
            let scene = (&memory, &mut world);
            let channel = (channel, number == "FLOAT");
            differ += differing((&mut device, &cover), scene, channel, size);
        }
        if differ != 0 {
            wrong.push((format, differ));
            println!("{format} ({widths:?} {number}): {differ} wrong");
        }
    }
    println!(
        "{formats} formats, 77824 values each: {} wrong",
        wrong.len()
    );
    assert_eq!(formats, 63);
    assert!(wrong.is_empty(), "{wrong:?}");
}
