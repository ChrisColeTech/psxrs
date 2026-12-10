//! A float operation's result carries `NoContraction` unless the device rounds each operation
//! alone (`ShaderRegisters::rounds_each_operation`, docs/waves/F1.md); there a product is
//! `fma(l, r, -0.0)` instead, so a compiler that fuses within an expression has no product to
//! fuse. In a vertex program, on the lane path and in the wave model; a pixel program is
//! neither (D5). The device side is `crates/gpu/tests/float_rounding.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{ShaderBinary, ShaderStage, compile, compile_lane, compile_wave};
use support::lane_programs::binary as lane_binary;
use support::wave_programs::{buffer, program};

/// `v_cvt_f32_u32 v3, v0`; `v_mul_f32 v3, v3, v3`; `v_add_f32 v3, v3, v3`.
const MUL_ADD: [u32; 3] = [0x7e06_0d00, 0x1006_0703, 0x0606_0703];
/// `exp param0 v3` (or `mrt0`), `s_endpgm`.
const PARAMETER: [u32; 3] = [0xf800_0201, 0x0000_0003, 0xbf81_0000];
const TARGET: [u32; 3] = [0xf800_1801, 0x0000_0003, 0xbf81_0000];
/// `v_lshlrev_b32 v1, 2, v0`; `buffer_store_dword v3, v1, s[0:3], 0 offen`; `s_endpgm`.
const STORE: [u32; 4] = [0x3402_0082, 0xe070_1000, 0x8000_0301, 0xbf81_0000];
/// `COMPUTE_PGM_RSRC2`: the output V#'s four user SGPRs.
const RESOURCES: u32 = 4 << 1;

/// How many results carry `NoContraction` (`OpDecorate` (71) <id> NoContraction (42)), and
/// how many are `GLSL.std.450` `Fma` (50) of `-0.0` (`OpExtInst` (12), eight words).
fn counted(spirv: &[u32]) -> (usize, usize) {
    support::spirv_val(spirv);
    let decorations = spirv.windows(3);
    let decorated = decorations
        .filter(|words| words[0] == 3 << 16 | 71 && words[2] == 42)
        .count();
    let fmas = spirv.windows(5);
    let fmas = fmas.filter(|words| words[0] == 8 << 16 | 12 && words[4] == 50);
    (decorated, fmas.count())
}

fn graphics(stage: ShaderStage, rounds: bool) -> (usize, usize) {
    let export = if stage == ShaderStage::Vertex {
        PARAMETER
    } else {
        TARGET
    };
    let words: Vec<u32> = MUL_ADD.iter().chain(&export).copied().collect();
    let mut binary = support::binary(stage, &words);
    binary.registers.rounds_each_operation = rounds;
    counted(&compile(&binary).expect("compiles").spirv)
}

fn compute(rounds: bool) -> ShaderBinary {
    let words: Vec<u32> = MUL_ADD.iter().chain(&STORE).copied().collect();
    let mut binary = program(&words, buffer(0x1000_0000, 0x1000));
    binary.registers.rounds_each_operation = rounds;
    binary
}

#[test]
fn a_vertex_program_is_decorated_only_where_the_device_fuses() {
    assert_eq!(graphics(ShaderStage::Vertex, false), (2, 0));
    assert_eq!(graphics(ShaderStage::Vertex, true), (0, 1));
}

#[test]
fn a_pixel_program_is_never_decorated() {
    assert_eq!(graphics(ShaderStage::Pixel, false), (0, 0));
    assert_eq!(graphics(ShaderStage::Pixel, true), (0, 0));
}

#[test]
fn the_wave_model_is_decorated_only_where_the_device_fuses() {
    let spirv = |rounds| {
        let module = compile_wave(&compute(rounds), RESOURCES).expect("compiles");
        counted(&module.spirv)
    };
    let (decorated, fmas) = spirv(false);
    assert!(
        decorated >= 2 && fmas == 0,
        "a multiply and an add at least"
    );
    let (decorated, fmas) = spirv(true);
    assert!(decorated == 0 && fmas >= 1, "{decorated}, {fmas}");
}

#[test]
fn the_lane_path_is_decorated_only_where_the_device_fuses() {
    let spirv = |rounds| {
        let plain = compute(rounds);
        let user = plain.registers.user_sgprs.clone();
        let mut binary = lane_binary(&MUL_ADD, user, RESOURCES, [64, 1, 1]);
        binary.code = plain.code;
        binary.registers.rounds_each_operation = rounds;
        let module = compile_lane(&binary).unwrap_or_else(|error| panic!("{error}"));
        let user = &binary.registers.user_sgprs;
        counted(&support::dispatch::spirv(&module, user))
    };
    assert_eq!(spirv(false), (2, 0));
    assert_eq!(spirv(true), (0, 1));
}
