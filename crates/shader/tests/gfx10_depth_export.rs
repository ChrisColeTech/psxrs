//! gfx10's depth (`exp mrtz`) and null exports (`translate/gfx10/depth_export.rs`): the depth
//! the program's Z format and depth control say the hardware takes, against the interpreter;
//! a null export's flags alone; a stencil export and missing registers refused by name.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::pixel::{S_ENDPGM, pixel};
use gfx10_support::world::World;
use shader::{Error, ExportTarget, Operation, ShaderBinary, compile};

/// v_mov_b32 v0, v2 (the pixel's x): a depth that differs between pixels.
const DEPTH: u32 = 0x7e00_0302;
/// exp mrtz, v0, off, off, off done vm
const MRTZ_X: [u32; 2] = [0xf800_1881, 0];
/// exp mrtz, v0, v1, off, off done vm
const MRTZ_XY: [u32; 2] = [0xf800_1883, 0x0000_0100];
/// exp null, off, off, off, off done vm
const NULL: [u32; 2] = [0xf800_1890, 0];
/// `SPI_SHADER_Z_FORMAT` 32_R and 32_GR; `DB_SHADER_CONTROL` with `Z_EXPORT_ENABLE` and
/// `KILL_ENABLE`, as GTA VI's programs have them, and with the stencil test value export too.
const R32: u32 = 1;
const GR32: u32 = 2;
const Z_EXPORT: u32 = 0x41;
const STENCIL_EXPORT: u32 = 0x43;

fn program(export: [u32; 2], depth_export: Option<(u32, u32)>) -> ShaderBinary {
    let mut binary = pixel(&[DEPTH, export[0], export[1], S_ENDPGM], 16);
    binary.registers.depth_export = depth_export;
    binary
}

fn exports(binary: &ShaderBinary) -> Vec<ExportTarget> {
    let compiled = compile(binary).unwrap_or_else(|error| panic!("{error}"));
    if let Some(Err(message)) = support::validate(&compiled.spirv) {
        panic!("spirv-val: {message}");
    }
    let block = compiled.ir.block.iter();
    block
        .filter_map(|effect| match effect {
            Operation::Export { target, .. } => Some(*target),
            _ => None,
        })
        .collect()
}

#[test]
fn the_depth_the_hardware_takes_is_exported() {
    let binary = program(MRTZ_X, Some((R32, Z_EXPORT)));
    assert_eq!(exports(&binary), [ExportTarget::Depth]);
    let compared = Program::new(binary);
    for seed in 0..64 {
        let found = compared.compare(&World::new(seed, 16));
        found.unwrap_or_else(|text| panic!("seed {seed}: {text}"));
    }
    // 32_GR with no stencil export bit: the stencil channel isn't taken.
    assert_eq!(
        exports(&program(MRTZ_XY, Some((GR32, Z_EXPORT)))),
        [ExportTarget::Depth]
    );
}

#[test]
fn a_depth_export_nothing_takes_and_a_null_export_carry_only_their_flags() {
    // Z format ZERO, or no Z_EXPORT_ENABLE.
    for registers in [(0, Z_EXPORT), (R32, Z_EXPORT & !1)] {
        assert!(exports(&program(MRTZ_X, Some(registers))).is_empty());
    }
    assert!(exports(&program(NULL, None)).is_empty());
}

#[test]
fn what_has_no_rule_is_refused_by_name() {
    for (binary, part) in [
        (program(MRTZ_X, None), "without the program's Z format"),
        (
            program(MRTZ_XY, Some((GR32, STENCIL_EXPORT))),
            "a stencil export",
        ),
        (program(MRTZ_X, Some((5, Z_EXPORT))), "Z format 5"),
    ] {
        let Err(Error::Decode { reason, .. }) = compile(&binary) else {
            panic!("compiled: {part}");
        };
        assert!(reason.contains(part), "{reason}");
    }
}
