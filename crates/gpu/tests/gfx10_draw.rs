//! Draws with a PS5 title's own programs, translated, on physical device 1. Opt-in:
//! `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<extracted title folder>`. The programs are read
//! when the test runs. `llvm-mc -mcpu=gfx1013` assembled the other words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx10_device::{Device, Draw, buffer, enabled};
use gfx10_support::title;
use gpu::model;
use shader::{
    CompiledShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, WordPath, compile,
};

const WIDTH: u32 = 16;
const HEIGHT: u32 = 10;

/// A program of the title by its file, with its user data.
fn program(name: &str, user_data: &[u32]) -> Option<CompiledShader> {
    let programs = title::programs(&title::folder()?);
    let found = programs.iter().find(|named| named.name == name);
    let program = &found.unwrap_or_else(|| panic!("no {name}")).program;
    let binary = program.binary(user_data.to_vec()).expect("its entry state");
    Some(compile(&binary).unwrap_or_else(|error| panic!("{name}: {error}")))
}

/// A pixel's center in clip space.
fn center(index: usize) -> [f32; 2] {
    let (x, y) = (index as u32 % WIDTH, index as u32 / WIDTH);
    let clip = |at: u32, size: u32| (2 * at + 1) as f32 / size as f32 - 1.0;
    [clip(x, WIDTH), clip(y, HEIGHT)]
}

/// `vex_clear_vv` and `pix_clear_p`. The colour is where the pixel program reads it: the first
/// four floats of the buffer its user data describes. The vertex program turns vertices 0 to 3
/// into the corners (-1, -1), (1, -1), (-1, 1) and (1, 1), so the number of vertices and the
/// first one say which pixels must be drawn.
#[test]
fn the_titles_clear_programs_fill_what_they_cover_with_their_colour() {
    // A gfx10 V# for one record of 16 bytes at 0x4000.
    let user_data = [0x4000, 16 << 16, 1, 0];
    let programs = (
        program("vex_clear_vv.ags", &[]),
        program("pix_clear_p.ags", &user_data),
    );
    let ((Some(vertex), Some(pixel)), true) = (programs, enabled()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    let source = &pixel.resources.buffers[0];
    assert_eq!(source.location, WordPath::user_data(0));
    assert_eq!(source.descriptor, Some(user_data));
    let mut device = Device::create();
    println!("{}", device.name);
    let list = PrimitiveTopology::TRIANGLE_LIST;
    let strip = PrimitiveTopology::TRIANGLE_STRIP;
    /// Whether the pixel with its center there must be drawn.
    type Covers = fn([f32; 2]) -> bool;
    let cases: [(_, _, Covers, usize); 3] = [
        (strip, (0, 4), |_| true, 160),
        (list, (0, 3), |[x, y]| x + y < 0.0, 80),
        // Vertices 1, 2 and 3: Vulkan's vertex index includes the first vertex.
        (list, (1, 3), |[x, y]| x + y > 0.0, 80),
    ];
    let colors = [
        ([0.2_f32, 0.4, 0.6, 0.8], [51_u8, 102, 153, 204]),
        ([1.0, 0.0, 0.4, 1.0], [255, 0, 102, 255]),
    ];
    for (topology, vertices, covers, expected) in cases {
        for (color, texel) in colors {
            // What comes after the colour must not be read.
            let memory: Vec<u32> = color.iter().chain(&[0.1; 4]).map(|v| v.to_bits()).collect();
            let texels = device.draw(Draw {
                vertex: &vertex,
                vertex_bindings: Vec::new(),
                pixel: &pixel,
                pixel_bindings: vec![buffer(&pixel, &memory)],
                format: Format::R8G8B8A8_UNORM,
                size: (WIDTH, HEIGHT),
                topology,
                vertices,
                indices: &[],
            });
            let filled = texels.iter().filter(|texel| **texel != 0).count();
            println!("{topology:?} {vertices:?} {color:?}: {filled} of 160 pixels drawn");
            assert_eq!(filled, expected);
            for (index, found) in texels.iter().enumerate() {
                let wanted = if covers(center(index)) { texel } else { [0; 4] };
                assert_eq!(found.to_le_bytes(), wanted, "pixel {index}");
            }
        }
    }
}

fn pixel_program(words: &[u32]) -> CompiledShader {
    // The perspective-center weights, and one 32-bit channel.
    let mut registers = ShaderRegisters::graphics(Vec::new(), 1 << 1);
    registers.color_formats = 1;
    translated(ShaderStage::Pixel, words, registers)
}

fn translated(stage: ShaderStage, words: &[u32], registers: ShaderRegisters) -> CompiledShader {
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    compile(&binary).unwrap_or_else(|error| panic!("{error}"))
}

/// Exports channel 0 (x) or 1 (y) of attribute 0 as one float: s_mov_b32 m0, s0;
/// v_interp_p1_f32 and v_interp_p2_f32 into v2; exp mrt0 v2; s_endpgm.
fn attribute(channel: u32) -> CompiledShader {
    let channel = channel << 8;
    pixel_program(&[
        0xbefc_0300,
        0xc808_0000 | channel,
        0xc809_0001 | channel,
        0xf800_1801,
        0x0000_0002,
        0xbf81_0000,
    ])
}

/// The toolkit's prologue, then one triangle that covers the target, with corners (-1, 1),
/// (-1, -3) and (3, 1) and w = 1 + the vertex index. Parameter 0's x is the index, and its y
/// is 1 at vertex 1 and 0 at the others.
const PERSPECTIVE: [u32; 36] = [
    0xbfa0_0001,
    0x93eb_ff03,
    0x0008_0008,
    0x8700_ff03,
    0x0000_00ff,
    0x8f6a_8c6b,
    0x887c_6a00,
    0xbf80_0000,
    0xbf90_0009,
    0x81ea_6bc0,
    0x90fe_6ac1,
    0xf800_0941,
    0x0000_0000,
    0x81ea_00c0,
    0xbf8c_ff0f,
    0x90fe_6ac1,
    0x3600_0a81, // v_and_b32 v0, 1, v5
    0x3602_0a82, // v_and_b32 v1, 2, v5
    0x7e00_0b00, // v_cvt_f32_i32 v0, v0
    0x7e02_0b01, // v_cvt_f32_i32 v1, v1
    0x7e04_0b05, // v_cvt_f32_i32 v2, v5
    0xd541_0003, // v_mad_f32 v3, v1, 2.0, -1.0
    0x03cd_e901,
    0xd541_0004, // v_mad_f32 v4, v0, -4.0, 1.0
    0x03c9_ef00,
    0x060c_04f2, // v_add_f32 v6, 1.0, v2
    0x1006_0d03, // v_mul_f32 v3, v3, v6
    0x1008_0d04, // v_mul_f32 v4, v4, v6
    0x7e0e_0280, // v_mov_b32 v7, 0
    0xf800_08cf, // exp pos0, v3, v4, v7, v6 done
    0x0607_0403,
    0xf800_020f, // exp param0, v2, v0, v7, v6
    0x0607_0002,
    0xbf81_0000, // s_endpgm
    0xbf9f_0000, // s_code_end
    0xbf9f_0000,
];

/// The largest difference between the attribute drawn and `expected` at the pixel centers.
fn difference(
    device: &mut Device,
    vertex: &CompiledShader,
    channel: u32,
    expected: impl Fn([f32; 2]) -> f32,
) -> f32 {
    let texels = device.draw(Draw {
        vertex,
        vertex_bindings: Vec::new(),
        pixel: &attribute(channel),
        pixel_bindings: Vec::new(),
        format: Format::R32_SFLOAT,
        size: (WIDTH, HEIGHT),
        topology: PrimitiveTopology::TRIANGLE_LIST,
        vertices: (0, 3),
        indices: &[],
    });
    let errors = texels.iter().enumerate().map(|(index, bits)| {
        let wanted = expected(center(index));
        (f32::from_bits(*bits) - wanted).abs()
    });
    errors.fold(0.0, f32::max)
}

/// Interpolation against its formula. `vexbg_vv`, the title's, has w = 1, so its coordinates
/// are linear. The other triangle's w is 1, 2 and 3, which a linear interpolation gets wrong.
#[test]
fn attributes_are_interpolated_with_perspective() {
    let (Some(background), true) = (program("vexbg_vv.ags", &[]), enabled()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    let mut device = Device::create();
    let linear = [
        difference(&mut device, &background, 0, |[x, _]| (x + 1.0) / 2.0),
        difference(&mut device, &background, 1, |[_, y]| (1.0 - y) / 2.0),
    ];
    let registers = ShaderRegisters::graphics(Vec::new(), 0);
    let vertex = translated(ShaderStage::Vertex, &PERSPECTIVE, registers);
    // How near a pixel is to each corner on the screen, then those weights over w.
    let perspective = |[x, y]: [f32; 2], values: [f32; 3]| {
        let (second, third) = ((1.0 - y) / 4.0, (x + 1.0) / 4.0);
        let screen = [1.0 - second - third, second, third];
        let weights = [screen[0], screen[1] / 2.0, screen[2] / 3.0];
        let sum: f32 = weights.iter().sum();
        let value: f32 = weights.iter().zip(values).map(|(w, v)| w * v).sum();
        (
            value / sum,
            screen.iter().zip(values).map(|(w, v)| w * v).sum::<f32>(),
        )
    };
    let (index, flag) = ([0.0, 1.0, 2.0], [0.0, 1.0, 0.0]);
    let divided = [
        difference(&mut device, &vertex, 0, |at| perspective(at, index).0),
        difference(&mut device, &vertex, 1, |at| perspective(at, flag).0),
    ];
    let undivided = difference(&mut device, &vertex, 0, |at| perspective(at, index).1);
    println!("largest differences: linear {linear:?}, perspective {divided:?}");
    println!("from a linear interpolation of the same triangle: {undivided}");
    assert!(linear.iter().chain(&divided).all(|error| *error < 1e-5));
    assert!(undivided > 0.1, "the triangle does not tell the two apart");
}
