//! Coverage batches 3 and 4: descriptors behind user-data pointers, constant buffers, user
//! data read as values, buffer loads, pixel position inputs, depth export, and the fetch
//! shader. Encodings are `llvm-mc -mcpu=bonaire` output.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    Error, ExportTarget, FetchAttribute, Generation, Input, Operation, ShaderBinary,
    ShaderRegisters, ShaderStage, ValueKind, WordPath, compile, parse_fetch_shader,
};
use support::{S_ENDPGM, bytes, export_x, smrd, v, vop1};

const V_MOV_B32: u32 = 385;
const S_LOAD_DWORDX4: u32 = 2;
const S_LOAD_DWORDX8: u32 = 3;
const S_BUFFER_LOAD_DWORD: u32 = 8;
/// `exp mrt0 v0, v1, v2, v3 done vm`.
const EXPORT_COLOR: [u32; 2] = [0xf800_180f, 0x0302_0100];

fn binary(stage: ShaderStage, user_words: usize, words: &[u32]) -> ShaderBinary {
    ShaderBinary {
        generation: Generation::Gfx7,
        stage,
        code: bytes(words),
        registers: ShaderRegisters::graphics(vec![0; user_words], support::PERSPECTIVE_CENTER),
    }
}

/// The value exported in channel x of the first export.
fn first_export(binary: &ShaderBinary) -> ValueKind {
    let compiled = compile(binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    compiled.ir.values[values[0].expect("x").0 as usize]
        .kind
        .clone()
}

#[test]
fn descriptors_behind_a_user_data_pointer_are_named_by_their_path() {
    // Fourteen user-data words; s[12:13] points to a table with a T# at dword 0 and an S# at
    // dword 8. The primitive mask is the SGPR after the user data, s14.
    let mut words = vec![0xbefc_030e]; // s_mov_b32 m0, s14
    words.extend_from_slice(&support::COPY_PIXEL[1..5]);
    words.extend_from_slice(&[
        smrd(S_LOAD_DWORDX8, 16, 12, 0),
        smrd(S_LOAD_DWORDX4, 24, 12, 8),
        0xf080_0f00, // image_sample v[0:3], v[2:3], s[16:23], s[24:27] dmask:0xf
        0x00c4_0002,
    ]);
    words.extend_from_slice(&EXPORT_COLOR);
    words.push(S_ENDPGM);
    let mut binary = binary(ShaderStage::Pixel, 14, &words);
    // Without the T#'s words the image type is unknown, and that is said.
    let error = compile(&binary).expect_err("the T# is behind a pointer");
    assert!(error.to_string().contains("was not supplied"), "{error}");
    let image_at = WordPath::user_data(12).behind(0);
    binary
        .registers
        .tables
        .push((image_at.clone(), vec![0, 0, 0, 0x9000_0000, 0, 0, 0, 0]));
    let compiled = compile(&binary).expect("compiles with the table words");
    assert!(support::spirv_val(&compiled.spirv));
    let plan = &compiled.resources;
    assert_eq!(plan.images[0].location, image_at);
    assert_eq!(plan.images[0].descriptor.expect("supplied")[3], 0x9000_0000);
    assert_eq!(plan.samplers[0].location, WordPath::user_data(12).behind(8));
    assert_eq!(plan.samplers[0].descriptor, None, "the draw reads the S#");
    assert_eq!((plan.images[0].binding, plan.samplers[0].binding), (0, 1));
    assert!(plan.words.is_empty(), "the pointer itself is not a value");
}

#[test]
fn constant_buffers_and_user_data_become_buffer_and_draw_words() {
    // s_buffer_load_dword s16, s[12:15], 0x50 ; v_mov_b32 v3, s16
    let load = [
        smrd(S_BUFFER_LOAD_DWORD, 16, 12, 0x50),
        vop1(V_MOV_B32, 3, 16),
    ];
    let mut words = load.to_vec();
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    let vertex = binary(ShaderStage::Vertex, 16, &words);
    assert!(matches!(
        first_export(&vertex),
        ValueKind::BufferWord { .. }
    ));
    let compiled = compile(&vertex).expect("compiles");
    let buffer = &compiled.resources.buffers[0];
    assert_eq!(buffer.location, WordPath::user_data(12));
    assert_eq!(buffer.descriptor, Some([0; 4]), "inline in user data");
    // v_mov_b32 v3, s5: a user-data word as a value goes through the draw-word block.
    let words = [
        vop1(V_MOV_B32, 3, 5),
        export_x(3)[0],
        export_x(3)[1],
        S_ENDPGM,
    ];
    let vertex = binary(ShaderStage::Vertex, 16, &words);
    assert_eq!(first_export(&vertex), ValueKind::UserData(5));
    let plan = compile(&vertex).expect("compiles").resources;
    assert_eq!(plan.words.len(), 1);
    assert_eq!(
        (plan.words[0].location.register, plan.words[0].index),
        (5, 0)
    );
    assert_eq!(plan.words_binding, Some(0));
}

#[test]
fn indexed_buffer_loads_scale_by_the_stride_in_the_descriptor() {
    // v_mov_b32 v13, v0 ; buffer_load_dword v5, v13, s[0:3], 0 idxen offset:48 ;
    // v_mov_b32 v3, v5
    let mut words = vec![
        vop1(V_MOV_B32, 13, v(0)),
        0xe030_2030,
        0x8000_050d,
        vop1(V_MOV_B32, 3, v(5)),
    ];
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    let vertex = binary(ShaderStage::Vertex, 16, &words);
    assert!(matches!(
        first_export(&vertex),
        ValueKind::BufferWord { .. }
    ));
    // The stride is word 1 of the V#, so that word is a draw word.
    let plan = compile(&vertex).expect("compiles").resources;
    assert_eq!(plan.words[0].location, WordPath::user_data(1));
    // tbuffer_load_format_xyzw v[19:22], v0, s[12:15], 32_32_32_32 float, idxen
    let typed = [0xebf3_2000, 0x8003_1300, vop1(V_MOV_B32, 3, v(22))];
    let mut words = typed.to_vec();
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    let vertex = binary(ShaderStage::Vertex, 16, &words);
    assert!(matches!(
        first_export(&vertex),
        ValueKind::BufferWord { .. }
    ));
    // The same load with data format 10 (8_8_8_8) is refused by name.
    words[0] = (words[0] & !(0xf << 19)) | 10 << 19;
    let error = compile(&binary(ShaderStage::Vertex, 16, &words)).expect_err("packed format");
    assert!(error.to_string().contains("data format 10"), "{error}");
}

#[test]
fn pixel_position_inputs_and_depth_export() {
    // SPI_PS_INPUT_ENA: perspective center (v0, v1), then position x in v2.
    // v_mov_b32 v1, v2 ; exp mrtz v1, v1, v1, v1 done vm
    let words = [vop1(V_MOV_B32, 1, v(2)), 0xf800_188f, 0x0101_0101, S_ENDPGM];
    let mut pixel = binary(ShaderStage::Pixel, 16, &words);
    pixel.registers.ps_input_enable = 1 << 1 | 1 << 8;
    assert_eq!(
        first_export(&pixel),
        ValueKind::Input(Input::FragmentPosition(0))
    );
    let compiled = compile(&pixel).expect("compiles");
    assert!(matches!(
        compiled.ir.block.first(),
        Some(Operation::Export {
            target: ExportTarget::Depth,
            ..
        })
    ));
}

#[test]
fn the_fetch_shader_gives_the_attribute_table_a_vertex_program_starts_from() {
    // v_add_i32 v0, vcc, s5, v0 ; s_load_dwordx4 s[8:11], s[2:3], 4 ; s_waitcnt lgkmcnt(0) ;
    // buffer_load_format_xyzw v[4:7], v0, s[8:11], 0 idxen ; s_setpc_b64 s[0:1]
    let fetch = [
        0x4a00_0005,
        smrd(S_LOAD_DWORDX4, 8, 2, 4),
        0xbf8c_007f,
        0xe00c_2000,
        0x8002_0400,
        0xbe80_2000,
        0xdead_beef, // whatever follows the return is not read
    ];
    let parsed = parse_fetch_shader(Generation::Gfx7, &bytes(&fetch)).expect("parses");
    let expected = FetchAttribute {
        register: 4,
        components: 4,
        table_register: 2,
        table_dword: 4,
        index_register: 0,
        offset: 0,
    };
    assert_eq!(parsed.attributes, [expected]);
    assert_eq!(parsed.vertex_offset_register, Some(5));
    assert_eq!(parsed.code_bytes, 24);
    let cut = parse_fetch_shader(Generation::Gfx7, &bytes(&fetch[..5])).expect_err("no return");
    assert!(cut.to_string().contains("s_setpc_b64"), "{cut}");

    // s_swappc_b64 s[0:1], s[0:1] ; exp pos0 v4, v5, v6, v7 done
    let words = [0xbe80_2100, 0xf800_08cf, 0x0706_0504, S_ENDPGM];
    let mut vertex = binary(ShaderStage::Vertex, 16, &words);
    let error = compile(&vertex).expect_err("no table");
    assert!(
        matches!(
            error,
            Error::Decode {
                field: "fetch shader",
                ..
            }
        ),
        "{error}"
    );
    vertex.registers.fetch = parsed.attributes;
    let kind = first_export(&vertex);
    assert_eq!(
        kind,
        ValueKind::VertexInput {
            attribute: 0,
            channel: 0
        }
    );
    let plan = compile(&vertex).expect("compiles").resources;
    assert_eq!(plan.vertex_inputs.len(), 1);
    assert_eq!(plan.vertex_inputs[0].location, 0);
}
