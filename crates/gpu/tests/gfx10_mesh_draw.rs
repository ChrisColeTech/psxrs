//! A fast-launch (mesh) draw on the device, by GTA VI's shape (`shaders.rpf@126f3b6`,
//! docs/waves/RDNA.md "W-MESH"): two workgroups (points) of two waves of 64. Lane 0 stores the
//! point (v5) to shared memory, `s_barrier`, every lane loads it and `v_readfirstlane_b32`
//! takes it; the first wave (s3 bits 24-27) sends `GS_ALLOC_REQ` for 3 vertices and 1
//! primitive; every lane exports `exp prim` (0, 1, 2), its vertex (lanes 0-2 make a triangle
//! with a vertical edge at x = 0 that covers the left half for point 0 and the right half for
//! point 1) and `param0` = point + 1. A pixel program writes param0's x. Every pixel against 1
//! (left) or 2 (right); lanes past the counts write nothing. Opt-in: `PSXRS_VULKAN=1` (and
//! `PSXRS_GPU_BUS`). `llvm-mc -mcpu=gfx1013` (wave64) assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx10_device::{Device, Draw, enabled};
use gpu::model;
use shader::{
    CompiledShader, DispatchEntry, Generation, MeshShape, ShaderBinary, ShaderRegisters,
    ShaderStage, compile,
};

const WIDTH: u32 = 16;
const HEIGHT: u32 = 8;
const POINTS: u32 = 2;

const MESH: [u32; 44] = [
    0xbefe_0481, // s_mov_b64 exec, 1
    0x7e00_0280, // v_mov_b32 v0, 0
    0xd834_0000, // ds_write_b32 v0, v5
    0x0000_0500,
    0xbefe_04c1, // s_mov_b64 exec, -1
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xbf8a_0000, // s_barrier
    0xd8d8_0000, // ds_read_b32 v1, v0
    0x0100_0000,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0x7e28_0501, // v_readfirstlane_b32 s20, v1: the point
    0x9395_ff03, // s_bfe_u32 s21, s3, 0x40018: the wave
    0x0004_0018,
    0xbf07_8015, // s_cmp_lg_u32 s21, 0
    0xbf85_0002, // s_cbranch_scc1 2
    0xb07c_3001, // s_movk_i32 m0, 0x3001: 3 vertices, 1 primitive
    0xbf90_0009, // s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)
    0xd765_0002, // v_mbcnt_lo_u32_b32 v2, -1, 0
    0x0201_00c1,
    0xd766_0002, // v_mbcnt_hi_u32_b32 v2, -1, v2
    0x0202_04c1,
    0xd746_0002, // v_lshl_add_u32 v2, s21, 6, v2: the invocation
    0x0409_0c15,
    0x7e06_02ff, // v_mov_b32 v3, 0x200400: the triangle (0, 1, 2)
    0x0020_0400,
    0xf800_0941, // exp prim v3, off, off, off done
    0x0000_0003,
    0xbf06_8014, // s_cmp_eq_u32 s20, 0
    0xbe96_03ff, // s_mov_b32 s22, 3.0
    0x4040_0000,
    0xbe98_03ff, // s_mov_b32 s24, -3.0
    0xc040_0000,
    0x8516_1618, // s_cselect_b32 s22, s24, s22
    0x7d84_0482, // v_cmp_eq_u32 vcc, 2, v2
    0xd501_0004, // v_cndmask_b32_e64 v4, 0, s22, vcc: x
    0x01a8_2c80,
    0x7d84_0481, // v_cmp_eq_u32 vcc, 1, v2
    0x7e0c_02ff, // v_mov_b32 v6, 3.0
    0x4040_0000,
    0x020a_0cf3, // v_cndmask_b32 v5, -1.0, v6, vcc: y
    0x7e0e_0280, // v_mov_b32 v7, 0
    0x7e10_02f2, // v_mov_b32 v8, 1.0
    0xf800_08cf, // exp pos0 v4, v5, v7, v8 done
    0x0807_0504,
];
const MESH_END: [u32; 5] = [
    0x8017_8114, // s_add_u32 s23, s20, 1
    0x7e12_0c17, // v_cvt_f32_u32 v9, s23
    0xf800_020f, // exp param0 v9, v9, v9, v9
    0x0909_0909,
    0xbf81_0000, // s_endpgm
];
/// s_mov_b32 m0, s0; v_interp_p1_f32 and v_interp_p2_f32 of attr0.x into v2; exp mrt0 v2.
const PIXEL: [u32; 6] = [
    0xbefc_0300,
    0xc808_0000,
    0xc809_0001,
    0xf800_1801,
    0x0000_0002,
    0xbf81_0000,
];

fn translated(stage: ShaderStage, words: &[u32], registers: ShaderRegisters) -> CompiledShader {
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    compile(&binary).unwrap_or_else(|error| panic!("{error}"))
}

fn mesh() -> (CompiledShader, MeshShape) {
    let shape = MeshShape {
        threads: 128,
        max_vertices: 128,
        max_primitives: 128,
    };
    let mut registers = ShaderRegisters::compute(Vec::new());
    registers.wave_size = 64;
    registers.workgroup_size = [shape.threads, 1, 1];
    registers.mesh = Some(shape);
    registers.dispatch = Some(DispatchEntry {
        group_ids: [false; 3],
        thread_ids: 0,
        ends_inside_group: false,
        shared_dwords: 32,
    });
    let words = [&MESH[..], &MESH_END].concat();
    (translated(ShaderStage::Mesh, &words, registers), shape)
}

#[test]
fn a_fast_launch_draw_of_two_points_draws_each_points_half() {
    if !enabled() {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let (program, shape) = mesh();
    let mut registers = ShaderRegisters::graphics(Vec::new(), 1 << 1);
    registers.color_formats = 1;
    let pixel = translated(ShaderStage::Pixel, &PIXEL, registers);
    let mut device = Device::create();
    println!("{}", device.name);
    let draw = Draw {
        vertex: &program,
        vertex_bindings: Vec::new(),
        pixel: &pixel,
        pixel_bindings: Vec::new(),
        format: Format::R32_SFLOAT,
        size: (WIDTH, HEIGHT),
        topology: PrimitiveTopology::TRIANGLE_LIST,
        vertices: (0, POINTS),
        indices: &[],
    };
    let texels = device.draw_shaped(draw, Some(shape));
    let mut wrong = 0;
    for (index, bits) in texels.iter().enumerate() {
        let x = index as u32 % WIDTH;
        let wanted = if x < WIDTH / 2 { 1.0 } else { 2.0 };
        if f32::from_bits(*bits) != wanted {
            wrong += 1;
            println!("pixel {index}: {}, not {wanted}", f32::from_bits(*bits));
        }
    }
    println!("{} pixels, {wrong} wrong", texels.len());
    assert_eq!(wrong, 0);
}
