//! `buffer_store_format_*` in every gfx10 buffer format and with every channel count (the
//! lead's live stop: GTA VI's fill `94382e5b` refused format 20 with four channels). GTA VI's
//! only `buffer_store_format_*` program is that fill, whose format is the dispatch's V#, so
//! every format is tested: each store's dwords are evaluated from the IR for many register
//! values and compared with the conversions written out from their definitions
//! (`gfx10_support/store_reference.rs`). `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::store_reference::{cases, expected};
use shader::gfx10::{BufferFormat, NumberFormat};
use shader::{
    DispatchEntry, Generation, Operation, Program, ShaderBinary, ShaderRegisters, ShaderStage,
    TexelAtomic, ValueId, ValueKind, compile_dispatch,
};

/// v_lshl_add_u32 v4, s8, 6, v0; v_mov_b32 v0..v3, s4..s7; then the store, s_endpgm.
const FILL: [u32; 6] = [
    0xd746_0004,
    0x0401_0c08,
    0x7e00_0204,
    0x7e02_0205,
    0x7e04_0206,
    0x7e06_0207,
];
/// buffer_store_format_x, _xy, _xyz, _xyzw v[0:3], v4, s[0:3], 0 idxen.
const STORES: [u32; 4] = [0xe010_2000, 0xe014_2000, 0xe018_2000, 0xe01c_2000];
const STORE_HIGH: u32 = 0x8000_0004;
const END: u32 = 0xbf81_0000;
const RESOURCES: u32 = 8 << 1 | 1 << 7;
const HIGH: u32 = 16 << 16;

fn binary(format: u32, channels: usize, data: [u32; 4]) -> ShaderBinary {
    let control = format << 12 | 0xfac;
    let user = vec![
        0x1000, HIGH, 64, control, data[0], data[1], data[2], data[3],
    ];
    let mut registers = ShaderRegisters::compute(user);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    let words = [&FILL[..], &[STORES[channels - 1], STORE_HIGH, END]].concat();
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// A stored value, from user data and constants.
fn word(program: &Program, user: &[u32], id: ValueId) -> u32 {
    match &program.values[id.0 as usize].kind {
        ValueKind::Constant(value) => *value,
        ValueKind::UserData(index) => user[usize::from(*index)],
        // The first thread of the first group: record 0, byte 0 (an element under a dword is
        // placed at its byte of the dword, which is the first).
        ValueKind::Input(_) => 0,
        ValueKind::Unary { op, value } => op.evaluate(word(program, user, *value)).expect("exact"),
        ValueKind::Binary { op, left, right } => op
            .evaluate(word(program, user, *left), word(program, user, *right))
            .expect("exact"),
        ValueKind::Select {
            condition,
            if_true,
            if_false,
        } => match bit(program, user, *condition) {
            true => word(program, user, *if_true),
            false => word(program, user, *if_false),
        },
        other => panic!("{other:?}"),
    }
}

fn bit(program: &Program, user: &[u32], id: ValueId) -> bool {
    match &program.values[id.0 as usize].kind {
        ValueKind::Flag(value) => *value,
        ValueKind::Compare {
            domain,
            mask,
            left,
            right,
        } => domain.compare(
            *mask,
            word(program, user, *left),
            word(program, user, *right),
        ),
        ValueKind::Logic { op, left, right } => {
            op.evaluate(bit(program, user, *left), bit(program, user, *right))
        }
        ValueKind::LogicNot { value } => !bit(program, user, *value),
        other => panic!("{other:?}"),
    }
}

/// The dwords the module for `number` and `channels` stores, for each case's registers.
fn stored(number: u32, channels: usize) -> Result<Vec<Vec<u32>>, shader::Error> {
    let module = compile_dispatch(&binary(number, channels, [0; 4]))?;
    let program = module.program();
    let values: Vec<ValueId> = (program.block.iter())
        .filter_map(|it| match it {
            // An element under a dword: the second update, `Or` with the element.
            Operation::StoreDword {
                update: Some(update),
                ..
            } if update.op != TexelAtomic::Or => None,
            Operation::StoreDword { value, .. } => Some(*value),
            _ => None,
        })
        .collect();
    let each = cases().into_iter().map(|data| {
        let user = binary(number, channels, data).registers.user_sgprs;
        values.iter().map(|id| word(program, &user, *id)).collect()
    });
    Ok(each.collect())
}

#[test]
fn every_format_of_whole_dwords_stores_its_converted_components() {
    let mut tested = 0;
    for number in 1..128 {
        let Some(format) = BufferFormat::of(number) else {
            continue;
        };
        let scaled = matches!(format.number, NumberFormat::Uscaled | NumberFormat::Sscaled);
        for channels in 1..=4 {
            let found = stored(number, channels);
            let odd = format.bytes() > 4 && !format.bytes().is_multiple_of(4);
            if scaled || odd {
                let text = found.expect_err("refused").to_string();
                assert!(text.contains(&format!("format {number} ")), "{text}");
                continue;
            }
            let found = found.unwrap_or_else(|e| panic!("{number} {channels}: {e}"));
            for (data, words) in cases().into_iter().zip(found) {
                let want = expected(format, channels, data);
                let what = format!("format {number}, {channels} channels, {data:08x?}");
                assert_eq!(words, want, "{what}");
                tested += 1;
            }
        }
    }
    assert!(tested > 5000, "{tested}");
}

/// An invalid format (0) stores the registers as dwords.
#[test]
fn format_0_stores_the_registers() {
    for channels in 1..=4 {
        let found = stored(0, channels).expect("compiles");
        for (data, words) in cases().into_iter().zip(found) {
            assert_eq!(words, data[..channels]);
        }
    }
}
