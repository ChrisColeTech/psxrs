//! When a module declares that it keeps NaN, infinity and -0.0, and that it is valid either way.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::exporting;
use shader::{Generation, ShaderBinary, ShaderStage, compile, compile_dispatch};

/// Execution mode 4461, `SignedZeroInfNanPreserve`, of 32 bits: `OpExecutionMode` (16).
fn declares(binary: &ShaderBinary) -> bool {
    let spirv = if binary.stage == ShaderStage::Compute {
        let module = compile_dispatch(binary).expect("compiles");
        support::dispatch::spirv(&module, &binary.registers.user_sgprs)
    } else {
        compile(binary).expect("compiles").spirv
    };
    support::spirv_val(&spirv);
    let mut modes = spirv.windows(4);
    modes.any(|words| words[0] == 4 << 16 | 16 && words[2..] == [4461, 32])
}

#[test]
fn the_mode_is_declared_only_where_the_device_has_it() {
    // v_mov_b32 v0, s0
    let gfx10 = exporting(&[0x7e00_0200]);
    for (mut binary, earlier) in [
        (support::copy_vertex(), false),
        (support::copy_pixel(), false),
        (gfx10, true),
    ] {
        let name = format!("{} {:?}", binary.generation, binary.stage);
        assert_eq!(declares(&binary), earlier, "{name}, not said");
        for preserves in [true, false] {
            binary.registers.preserves_special_floats = Some(preserves);
            assert_eq!(declares(&binary), preserves, "{name}, {preserves}");
        }
    }
}

/// Vulkan requires it of a vertex or pixel stage's buffers on a device without stores there
/// (VUID-RuntimeSpirv-NonWritable-06340 and 06341).
#[test]
fn a_gfx7_buffer_that_is_only_read_is_marked_read_only() {
    // s_buffer_load_dword s4, s[0:3], 0; v_mov_b32 v3, s4; exp mrt0 (or param0), v3
    for (stage, export) in [
        (ShaderStage::Pixel, [0xf800_1801, 0x0000_0003]),
        (ShaderStage::Vertex, [0xf800_0201, 0x0000_0003]),
    ] {
        let words = [0xc202_0100, 0x7e06_0204, export[0], export[1], 0xbf81_0000];
        let spirv = compile(&support::binary(stage, &words))
            .expect("compiles")
            .spirv;
        support::spirv_val(&spirv);
        // OpDecorate (71) <id> NonWritable (24)
        let mut decorations = spirv.windows(3);
        let marked = decorations.any(|words| words[0] == 3 << 16 | 71 && words[2] == 24);
        assert!(marked, "{stage:?}");
    }
}

#[test]
fn a_compute_module_never_declares_it() {
    let mut binary = exporting(&[]);
    // v_lshlrev_b32 v1, 2, v0; buffer_store_dword v0, v1, s[0:3], 0 offen; s_endpgm
    let words = [0x3402_0082_u32, 0xe070_1000, 0x8000_0001, 0xbf81_0000];
    binary.code = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    (binary.generation, binary.stage) = (Generation::Gfx10, ShaderStage::Compute);
    for preserves in [None, Some(true)] {
        binary.registers.preserves_special_floats = preserves;
        assert!(!declares(&binary), "{preserves:?}");
    }
}
