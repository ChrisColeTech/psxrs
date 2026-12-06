//! A fast-launch primitive program (`VGT_SHADER_STAGES_EN` 0x82030) is a mesh program: its
//! workgroup and output limits come from its registers (GTA VI's `shaders.rpf@126f3b6`
//! values), and shapes other than one point in, triangles out are refused by name.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::lane_values::evaluated;
use shader::gfx10::WaveSize;
use shader::{
    AgcProgram, AgcRegister, AgcShader, AgcSpecials, AgcStage, MeshShape, ShaderStage, compile,
    fetch_plan,
};

const fn register(index: u32, value: u32) -> AgcRegister {
    AgcRegister { index, value }
}

/// GTA VI's fast-launch program's registers, with `group` in `GE_CNTL` and `output` in
/// `VGT_GS_OUT_PRIM_TYPE`.
fn mesh(group: u32, output: u32) -> AgcProgram {
    let context = [register(0x1ff, 0x80), register(0x2d3, 0x80)];
    let shader = [register(0x08a, 0x022c_0104), register(0x08b, 0x0009_0014)];
    AgcProgram {
        object_offset: 0,
        code_offset: 0,
        shader: AgcShader {
            stage: AgcStage::Geometry,
            wave: WaveSize::Wave64,
            shader_bytes: 0,
            context: context.to_vec(),
            shader: shader.to_vec(),
            specials: AgcSpecials {
                geometry_control: register(0x25b, group),
                stages_enable: register(0x2d5, 0x0008_2030),
                dispatch_modifier: 0,
                user_data_range: [0, 0xa],
                draw_modifier: 0x4000_0000,
                output_primitive: register(0x29b, output),
                user_vgprs: register(0x262, 0),
            },
            inputs: Vec::new(),
            outputs: Vec::new(),
        },
        code: Vec::new(),
        hash: 0x9217_6903,
    }
}

#[test]
fn a_fast_launch_program_is_a_mesh_program_of_its_registers_limits() {
    let binary = mesh(0x201, 2).binary(vec![0; 10]).expect("a mesh program");
    assert_eq!(binary.stage, ShaderStage::Mesh);
    let shape = MeshShape {
        threads: 128,
        max_vertices: 128,
        max_primitives: 128,
    };
    assert_eq!(binary.registers.mesh, Some(shape));
    assert_eq!(binary.registers.workgroup_size, [128, 1, 1]);
    // LDS_SIZE 1: one block of 128 bytes.
    let shared = binary.registers.dispatch.map(|it| it.shared_dwords);
    assert_eq!(shared, Some(32));
}

/// GTA VI's shape, small (`llvm-mc -mcpu=gfx1013`, wave64): lane 0 stores the point (v5) to
/// shared memory, `s_barrier`, every lane loads it and `v_readfirstlane_b32 s20` takes it;
/// `s_bfe_u32 s21, s3, 24, 4` (the wave); `s_movk_i32 m0, 0x3001` and `s_sendmsg
/// GS_ALLOC_REQ` (3 vertices, 1 primitive); the lane's index (`v_mbcnt`, plus 64 times the
/// wave); `s_cbranch_cdbgsys` to a debugger's handler after `s_endpgm` (`s_swappc_b64`, a
/// branch back); `exp prim` of the triangle (0, 1, 2), `exp pos0` and `exp param0` of the
/// index and the point as floats.
const PROGRAM: [u32; 35] = [
    0xbefe_0481,
    0x7e00_0280,
    0xd834_0000,
    0x0000_0500,
    0xbefe_04c1,
    0xbf8c_c07f,
    0xbf8a_0000,
    0xd8d8_0000,
    0x0100_0000,
    0xbf8c_c07f,
    0x7e28_0501,
    0x9395_ff03,
    0x0004_0018,
    0xb07c_3001,
    0xbf90_0009,
    0xd765_0002,
    0x0201_00c1,
    0xd766_0002,
    0x0202_04c1,
    0xd746_0002,
    0x0409_0c15,
    0x7e06_02ff,
    0x0020_0400,
    0xbf97_0009,
    0xf800_0941,
    0x0000_0003,
    0x7e08_0d02,
    0x7e0a_0c14,
    0xf800_08cf,
    0x0504_0504,
    0xf800_020f,
    0x0405_0405,
    0xbf81_0000,
    0xbe8e_210e,
    0xbf82_fffa,
];
/// `OpSetMeshOutputsEXT` and `OpEntryPoint`'s `MeshEXT`.
const SET_MESH_OUTPUTS: u32 = 5295;
const MESH_MODEL: u32 = 5365;

#[test]
fn a_mesh_program_stages_its_exports_and_passes_spirv_val() {
    let mut program = mesh(0x201, 2);
    program.code = PROGRAM.iter().flat_map(|word| word.to_le_bytes()).collect();
    let binary = program.binary(vec![0; 10]).expect("a mesh program");
    // The draw's plan reads the same program: the debugger's handler is dropped there too.
    fetch_plan(&binary).expect("a fetch plan");
    let compiled = compile(&binary).expect("compiles");
    let opcodes: Vec<u32> = compiled.spirv[5..]
        .iter()
        .map(|word| word & 0xffff)
        .collect();
    assert!(opcodes.contains(&SET_MESH_OUTPUTS));
    assert!(compiled.spirv.contains(&MESH_MODEL));
    assert!(
        support::spirv_val(&compiled.spirv),
        "spirv-val is installed and passes"
    );
}

/// Each lane loads the dword at its place in the wave (`v_mbcnt`), and `v_readfirstlane_b32`
/// takes the first lane's; `exp param0` holds the first lane's (x) and the lane's own (y).
const LANE_LOADS: [u32; 21] = [
    0xbefe_04c1, // s_mov_b64 exec, -1
    0xd765_0001, // v_mbcnt_lo_u32_b32 v1, -1, 0
    0x0201_00c1,
    0xd766_0001, // v_mbcnt_hi_u32_b32 v1, -1, v1
    0x0202_02c1,
    0x3402_0282, // v_lshlrev_b32 v1, 2, v1
    0xe030_1000, // buffer_load_dword v2, v1, s[8:11], 0 offen (user data 0-3)
    0x8002_0201,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x7e08_0502, // v_readfirstlane_b32 s4, v2
    0x7e06_0204, // v_mov_b32 v3, s4
    0xb07c_3001, // s_movk_i32 m0, 0x3001; s_sendmsg GS_ALLOC_REQ
    0xbf90_0009,
    0x7e08_0280, // v_mov_b32 v4, 0; exp prim v4; exp pos0 v3 x4; exp param0 v3, v2, v3, v2
    0xf800_0941,
    0x0000_0004,
    0xf800_08cf,
    0x0303_0303,
    0xf800_020f,
    0x0203_0203,
    0xbf81_0000,
];

/// With EXEC every lane, the first lane is the wave's lane 0, and the value is computed again
/// for it (`translate/gfx10/lanes/first.rs`): its load is at lane 0's address, not the lane's.
#[test]
fn the_first_lane_of_a_load_reads_lane_0s_address() {
    let mut program = mesh(0x201, 2);
    program.code = LANE_LOADS.iter().flat_map(|w| w.to_le_bytes()).collect();
    let binary = program.binary(vec![0; 10]).expect("a mesh program");
    let compiled = compile(&binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val");
    let parameter = compiled.ir.block.iter().find_map(|it| match it {
        shader::Operation::Export {
            target: shader::ExportTarget::Parameter(0),
            values,
            ..
        } => Some(*values),
        _ => None,
    });
    let [Some(first), Some(own), ..] = parameter.expect("exp param0") else {
        panic!("channels");
    };
    for thread in [0, 5, 63, 64, 70, 127] {
        let place = thread % 64;
        let ir = &compiled.ir;
        assert_eq!(evaluated(ir, thread, own), place * 7 + 1, "thread {thread}");
        assert_eq!(
            evaluated(ir, thread, first),
            1,
            "thread {thread}: lane 0's dword 0"
        );
    }
}

#[test]
fn other_fast_launch_shapes_are_refused_by_name() {
    for (group, output, field) in [(0x402, 2, "GE_CNTL"), (0x201, 1, "VGT_GS_OUT_PRIM_TYPE")] {
        let error = mesh(group, output)
            .binary(vec![0; 10])
            .expect_err("refused");
        assert!(error.to_string().contains(field), "{error}");
    }
}
