//! A program's entry state comes from its own register tables, and a value that the rules do
//! not cover is refused by the register's name. The values are the title's, unless a test
//! changes one.
#![allow(clippy::expect_used)]

use shader::gfx10::WaveSize;
use shader::{AgcProgram, AgcRegister, AgcShader, AgcSpecials, AgcStage, ShaderStage};

const fn register(index: u32, value: u32) -> AgcRegister {
    AgcRegister { index, value }
}

fn program(stage: AgcStage, context: &[AgcRegister], shader: &[AgcRegister]) -> AgcProgram {
    let none = register(0, 0);
    AgcProgram {
        object_offset: 0,
        code_offset: 0,
        shader: AgcShader {
            stage,
            wave: WaveSize::Wave64,
            shader_bytes: 0,
            context: context.to_vec(),
            shader: shader.to_vec(),
            specials: AgcSpecials {
                geometry_control: none,
                stages_enable: register(0x2d5, 0x0200_2000),
                dispatch_modifier: 0,
                user_data_range: [0; 2],
                draw_modifier: 0,
                output_primitive: none,
                user_vgprs: none,
            },
            inputs: Vec::new(),
            outputs: Vec::new(),
        },
        code: Vec::new(),
        hash: 0,
    }
}

fn pixel() -> AgcProgram {
    let context = [
        register(0x1c5, 0x9),
        register(0x1b3, 0x302),
        register(0x1b4, 0x302),
        register(0x1b8, 0x0100_0000),
    ];
    let shader = [register(0x00a, 0x022c_0148), register(0x00b, 0x0000_0018)];
    program(AgcStage::Pixel, &context, &shader)
}

fn geometry() -> AgcProgram {
    let shader = [register(0x08a, 0x622c_0143), register(0x08b, 0x0003_0014)];
    let context = [register(0x207, 0x0124_0000)];
    program(AgcStage::Geometry, &context, &shader)
}

#[test]
fn the_user_data_count_has_a_sixth_bit() {
    let mut pixel = pixel();
    assert_eq!(pixel.user_data_count(), Ok(12));
    // `video_blur`'s: only the bit apart from the others.
    pixel.shader.shader[1].value = 0x0800_0000;
    assert_eq!(pixel.user_data_count(), Ok(32));
    assert_eq!(geometry().user_data_count(), Ok(10));
    let compute = [register(0x213, 0x0800_0098)];
    let compute = program(AgcStage::Compute, &[], &compute);
    assert_eq!(
        compute.user_data_count(),
        Ok(12),
        "compute has no sixth bit"
    );
    let error = geometry().binary(vec![0; 9]).expect_err("one word short");
    assert!(error.to_string().contains("9 words"), "{error}");
}

#[test]
fn inputs_and_formats_come_from_the_tables() {
    let binary = pixel().binary(vec![7; 12]).expect("a pixel program");
    assert_eq!(binary.stage, ShaderStage::Pixel);
    assert_eq!(binary.registers.ps_input_enable, 0x302);
    assert_eq!(binary.registers.color_formats, 0x9);
    assert_eq!(binary.registers.user_sgprs, [7; 12]);
    let binary = geometry().binary(vec![0; 10]).expect("a vertex program");
    assert_eq!(binary.stage, ShaderStage::Vertex);
}

#[test]
fn register_values_outside_the_rules_are_refused_by_name() {
    type Change = fn(&mut AgcProgram);
    let pixel_changes: [(Change, &str); 5] = [
        // Inputs that take registers but are not loaded.
        (|p| p.shader.context[2].value = 0x702, "SPI_PS_INPUT_ENA"),
        // The position at the sample, not at the pixel center.
        (|p| p.shader.context[3].value |= 2 << 16, "SPI_BARYC_CNTL"),
        // Denormals kept, then IEEE handling of NaN.
        (|p| p.shader.shader[0].value |= 0x30 << 12, "float mode"),
        (|p| p.shader.shader[0].value |= 1 << 23, "float mode"),
        (|p| p.shader.context.clear(), "SPI_PS_INPUT_ENA"),
    ];
    let geometry_changes: [(Change, &str); 4] = [
        // No pass-through bit: the program builds its own primitives.
        (
            |p| p.shader.specials.stages_enable.value = 0x2000,
            "VGT_SHADER_STAGES_EN",
        ),
        // With a hull stage in front as well.
        (
            |p| p.shader.specials.stages_enable.value |= 4,
            "VGT_SHADER_STAGES_EN",
        ),
        // The instance index is not loaded.
        (
            |p| p.shader.shader[1].value = 0x0001_0014,
            "ES_VGPR_COMP_CNT",
        ),
        (|p| p.shader.shader[0].value &= !(1 << 21), "float mode"),
    ];
    let both = [
        (pixel(), &pixel_changes[..], 12),
        (geometry(), &geometry_changes[..], 10),
    ];
    for (program, changes, user_data) in both {
        for (change, field) in changes {
            let mut changed = program.clone();
            change(&mut changed);
            let error = changed.binary(vec![0; user_data]).expect_err(field);
            let text = error.to_string();
            assert!(text.contains(&format!("field {field}")), "{text}");
        }
    }
    // A wave of 32 keeps its size; only a vertex program, whose prologue is read for 64
    // lanes, is refused one.
    let mut narrow = pixel();
    narrow.shader.wave = WaveSize::Wave32;
    let binary = narrow
        .binary(vec![0; 12])
        .expect("a pixel program of 32 lanes");
    assert_eq!(binary.registers.wave_size, 32);
    let mut narrow = geometry();
    narrow.shader.wave = WaveSize::Wave32;
    assert!(narrow.binary(vec![0; 10]).is_err());
}
