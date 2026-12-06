//! A fast-launch primitive program (`VGT_SHADER_STAGES_EN` 0x82030) is a mesh program: its
//! workgroup and output limits come from its registers (GTA VI's `shaders.rpf@126f3b6`
//! values), and shapes other than one point in, triangles out are refused by name.
#![allow(clippy::expect_used, clippy::panic)]

use shader::gfx10::WaveSize;
use shader::{
    AgcProgram, AgcRegister, AgcShader, AgcSpecials, AgcStage, MeshShape, ShaderStage, compile,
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
    let error = compile(&binary).expect_err("not translated yet");
    assert!(error.to_string().contains("not translated yet"), "{error}");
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
