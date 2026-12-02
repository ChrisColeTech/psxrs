#![allow(clippy::expect_used)]

use shader::ExportControl;

use super::{exports, state};
use crate::model::{Error, Registers};

const AT: u64 = 0x1234_5600;
/// Data format 11, number type 7.
const INFO: u32 = 11 << 2 | 7 << 8;
const VIEW: u32 = 0xa31b;
const INFO_WORD: u32 = 0xa31c;
const ATTRIBUTE: u32 = 0xa31d;
const TARGET_MASK: u32 = 0xa08e;
const SHADER_MASK: u32 = 0xa08f;
const EXPORT_FORMAT: u32 = 0xa1c5;
const BLEND: u32 = 0xa1e0;
const CONTROL: u32 = 0xa202;

/// A plain draw's registers, then `changes`.
fn registers(changes: &[(u32, u32)]) -> Registers {
    let plain = [
        (VIEW, 0),
        (INFO_WORD, INFO),
        (ATTRIBUTE, 14),
        (TARGET_MASK, 0xf),
        (SHADER_MASK, 0x3),
        (EXPORT_FORMAT, 2),
        (BLEND, 0),
        (CONTROL, 0xcc_0010),
    ];
    let mut registers = Registers::new().expect("registers");
    for (register, value) in plain.iter().chain(changes) {
        registers.write(*register, &[*value]).expect("a register");
    }
    registers
}

/// The refusal names the target, its address and `part`.
fn refused(result: Result<(), Error>, part: &str) {
    let text = result.expect_err(part).to_string();
    for part in ["a target of two 32-bit floats", "at 0x12345600", part] {
        assert!(text.contains(part), "{part}: {text}");
    }
}

#[test]
fn each_state_that_changes_the_texels_is_refused_by_name() {
    assert!(state(&registers(&[]), AT).is_ok());
    for (change, part) in [
        ((VIEW, 1), "a first slice (0x1)"),
        ((INFO_WORD, INFO | 2), "an endian swap (0x2)"),
        ((INFO_WORD, INFO | 1 << 13), "fast clear (0x2000)"),
        ((INFO_WORD, INFO | 1 << 14), "compression (0x4000)"),
        ((INFO_WORD, INFO | 1 << 15), "a blend clamp (0x8000)"),
        ((INFO_WORD, INFO | 1 << 28), "DCC (0x10000000)"),
        ((ATTRIBUTE, 14 | 1 << 12), "more than one sample (0x1000)"),
        ((ATTRIBUTE, 14 | 1 << 15), "more than one sample (0x8000)"),
        ((CONTROL, 0x66_0010), "logic operation 0x66"),
        ((SHADER_MASK, 1), "channels 0x3 written and shader mask 0x1"),
    ] {
        refused(state(&registers(&[change]), AT), part);
        // It changes nothing when no channel is written.
        let off = registers(&[change, (TARGET_MASK, 0xc)]);
        assert!(state(&off, AT).is_ok(), "{part}: nothing is written");
    }
}

/// The last slice, the tile mode and the Pro layout don't change what the draw writes.
/// Blending isn't checked here: `blend::equation` decides it. A channel that isn't written
/// needs no export.
#[test]
fn what_changes_nothing_is_not_refused() {
    for changes in [
        &[(VIEW, 5 << 13)][..],
        &[(ATTRIBUTE, 8)],
        &[(INFO_WORD, INFO | 1 << 31)],
        &[(BLEND, 0x504)],
        &[(BLEND, 1 << 30), (INFO_WORD, INFO | 1 << 16)],
        &[(SHADER_MASK, 1), (TARGET_MASK, 1)],
    ] {
        assert!(state(&registers(changes), AT).is_ok(), "{changes:x?}");
    }
}

fn export(target: u8, enable: u8, compressed: bool) -> ExportControl {
    ExportControl {
        enable,
        target,
        compressed,
        done: true,
        valid_mask: true,
    }
}

#[test]
fn an_export_must_be_what_its_format_says_and_have_what_is_written() {
    let check = |format: u32, mask: u32, list: &[ExportControl]| {
        let registers = registers(&[(EXPORT_FORMAT, format), (TARGET_MASK, mask)]);
        exports(&registers, list, AT)
    };
    let (pair, red, green) = (
        export(0, 3, false),
        export(0, 1, false),
        export(0, 2, false),
    );
    let halves = export(0, 0xf, true);
    for (format, mask, list) in [
        (2, 0xf, &[pair][..]),
        (2, 1, &[red]),
        (2, 2, &[green]),
        // Only target 0's field counts, and only its exports.
        (0x42, 0xf, &[pair, export(1, 1, true)]),
        (4, 0xf, &[halves]),
        (4, 3, &[export(0, 1, true)]),
        (4, 3, &[export(0, 2, true)]),
        // An export that only carries its flags writes nothing.
        (2, 3, &[pair, export(0, 0, true)]),
        // Nothing is written.
        (0, 0xc, &[]),
    ] {
        let found = check(format, mask, list);
        assert!(found.is_ok(), "{format:#x} {mask:#x} {list:?}: {found:?}");
    }
    for format in [0, 1, 3, 5, 6, 7, 8, 9] {
        let part = format!("export format {format:#x}");
        refused(check(format, 3, &[pair]), &part);
    }
    let none = "a program that exports no colour";
    refused(check(2, 3, &[export(8, 1, false)]), none);
    refused(check(2, 3, &[export(0, 0, false)]), none);
    for (format, mask, list, part) in [
        (2, 3, &[halves][..], "channels 0xf (compressed: true)"),
        (4, 3, &[pair], "channels 0x3 (compressed: false)"),
        (2, 3, &[red], "0x3 written and an export of channels 0x1"),
        (2, 1, &[green], "0x1 written and an export of channels 0x2"),
        (4, 3, &[export(0, 0xc, true)], "an export of channels 0xc"),
        // Every export counts, not only the first.
        (2, 3, &[pair, red], "an export of channels 0x1"),
    ] {
        refused(check(format, mask, list), part);
    }
}

/// A blend of the source's alpha, with alpha in the shader mask, needs an export that has
/// one: four halves with their second pair. Without the blend, or with alpha masked out, the
/// same exports are drawn.
#[test]
fn a_blend_of_the_source_alpha_needs_an_exported_alpha() {
    let check = |format: u32, shader_mask: u32, blend: u32, list: &[ExportControl]| {
        let changes = [
            (EXPORT_FORMAT, format),
            (SHADER_MASK, shader_mask),
            (BLEND, blend),
        ];
        exports(&registers(&changes), list, AT)
    };
    let run_47 = 1 << 30 | 0x504;
    let (halves, red_green) = (export(0, 0xf, true), export(0, 3, true));
    check(4, 0xf, run_47, &[halves]).expect("an alpha");
    let one_of_each = export(0, 0x9, true);
    check(4, 0xf, run_47, &[one_of_each]).expect("one bit turns on each pair");
    check(4, 0xf, 1 << 30 | 0x101, &[red_green]).expect("no alpha is read");
    check(4, 0xf, 0x504, &[red_green]).expect("blending is off");
    check(4, 0x3, run_47, &[red_green]).expect("alpha is masked out, so it is 1");
    check(2, 0x3, run_47, &[export(0, 3, false)]).expect("masked, from two channels");
    let part = "a blend of the source's alpha and export format";
    refused(check(4, 0xf, run_47, &[red_green]), part);
    refused(check(4, 0xf, run_47, &[halves, red_green]), part);
    refused(check(2, 0xf, run_47, &[export(0, 3, false)]), part);
}
