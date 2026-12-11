//! A gfx7 compressed export to a target whose `SPI_SHADER_COL_FORMAT` is a normalized 16-bit
//! one: the registers hold what `v_cvt_pknorm_u16_f32` / `v_cvt_pknorm_i16_f32` packed, not
//! halves. First Light's G-buffer packs its normals this way; read as halves, every word of
//! 0x3c00 or more was 1.0 or more and every word of 0x8000 or more was negative, so the
//! target held 0 or 65535 nearly everywhere and the lighting had no normals.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{ExportTarget, Operation, ShaderStage, ValueKind, compile};
use support::{LITERAL, S_ENDPGM, vop1};

const V_MOV_B32: u32 = 385;
/// `exp mrt0 v1, v2, off, off done compr`: all four channels, two to a register.
const EXPORT_COMPRESSED: [u32; 2] = [0xf800_0c0f, 0x0000_0201];
/// Low and high words of the two registers: 0x8000 and 0xffff, then 0x3c00 and 0.
const PACKED: [u32; 2] = [0xffff_8000, 0x0000_3c00];

/// What target 0 receives of `PACKED` when the register's field for it is `format`.
fn exported(format: u32) -> [f32; 4] {
    words(format).map(f32::from_bits)
}

/// The same, as the words the module hands the target.
fn words(format: u32) -> [u32; 4] {
    let mut words = Vec::new();
    for (register, bits) in (1..).zip(PACKED) {
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), bits]);
    }
    words.extend_from_slice(&EXPORT_COMPRESSED);
    words.push(S_ENDPGM);
    let mut binary = support::binary(ShaderStage::Pixel, &words);
    binary.registers.color_formats = format;
    let compiled = compile(&binary).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let found = compiled
        .ir
        .block
        .iter()
        .find_map(|operation| match operation {
            Operation::Export {
                target: ExportTarget::RenderTarget(0),
                values,
                ..
            } => Some(*values),
            _ => None,
        });
    let values = found.unwrap_or_else(|| panic!("no export: {:?}", compiled.ir.block));
    values.map(
        |value| match &compiled.ir.values[value.expect("a channel").0 as usize].kind {
            ValueKind::Constant(bits) => *bits,
            other => panic!("not a constant: {other:?}"),
        },
    )
}

/// `UINT16_ABGR` (7) and `SINT16_ABGR` (8): what `v_cvt_pk_u16_u32` / `v_cvt_pk_i16_i32`
/// packed, each word as it is, zero- or sign-extended, to a target of integers.
#[test]
fn an_integer_target_takes_each_word_as_it_is() {
    assert_eq!(words(7), [0x8000, 0xffff, 0x3c00, 0]);
    assert_eq!(words(8), [0xffff_8000, 0xffff_ffff, 0x3c00, 0]);
}

#[test]
fn a_float_target_takes_halves() {
    for format in [0, 4] {
        let [first, second, third, fourth] = exported(format);
        assert_eq!(first.to_bits(), (-0.0_f32).to_bits());
        assert!(second.is_nan());
        assert_eq!([third, fourth], [1.0, 0.0]);
    }
}

#[test]
fn an_unsigned_normalized_target_takes_each_word_over_65535() {
    let step = 1.0 / 65535.0;
    let wanted = [32768.0 * step, 65535.0 * step, 15360.0 * step, 0.0];
    assert_eq!(exported(5), wanted);
}

#[test]
fn a_signed_normalized_target_takes_each_word_over_32767() {
    let step = 1.0 / 32767.0;
    // -32768 is -1.0 too; 0xffff is -1 of 32767.
    assert_eq!(exported(6), [-1.0, -step, 15360.0 * step, 0.0]);
}

/// Another target's field does not change target 0's export.
#[test]
fn the_field_is_the_targets_own() {
    assert_eq!(exported(5 << 4)[2], 1.0);
}
