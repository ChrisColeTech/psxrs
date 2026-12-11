//! `buffer_store_format_d16_*` in every gfx10 buffer format with a rule: each store's dwords
//! are evaluated from the IR for many register values and compared with the 32-bit store of
//! the values the 16-bit halves stand for (`gfx10_support/store_reference.rs`). Channel `n`
//! is a half of register `n / 2`; `_hi_x` takes the high half. `llvm-mc -mcpu=gfx1013`
//! assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::interpreter::half_to_float;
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
/// buffer_store_format_d16_x, _xy, _xyz, _xyzw v[0:1], v4, s[0:3], 0 idxen, and _hi_x v0.
const STORES: [u32; 5] = [
    0xe210_2000,
    0xe214_2000,
    0xe218_2000,
    0xe21c_2000,
    0xe09c_2000,
];
const STORE_HIGH: u32 = 0x8000_0004;
const END: u32 = 0xbf81_0000;
const RESOURCES: u32 = 8 << 1 | 1 << 7;
const HIGH: u32 = 16 << 16;

fn binary(format: u32, store: usize, data: [u32; 4]) -> ShaderBinary {
    let control = format << 12 | 0xfac;
    let user = vec![
        0x1000, HIGH, 64, control, data[0], data[1], data[2], data[3],
    ];
    let mut registers = ShaderRegisters::compute(user);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    let words = [&FILL[..], &[STORES[store], STORE_HIGH, END]].concat();
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

fn word(program: &Program, user: &[u32], id: ValueId) -> u32 {
    match &program.values[id.0 as usize].kind {
        ValueKind::Constant(value) => *value,
        ValueKind::UserData(index) => user[usize::from(*index)],
        // The first thread of the first group: record 0, byte 0.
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

/// The dwords the module for `number` and `store` stores, for each case's registers.
fn stored(number: u32, store: usize) -> Result<Vec<Vec<u32>>, shader::Error> {
    let module = compile_dispatch(&binary(number, store, [0; 4]))?;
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
        let user = binary(number, store, data).registers.user_sgprs;
        values.iter().map(|id| word(program, &user, *id)).collect()
    });
    Ok(each.collect())
}

/// The 32-bit register value a 16-bit half stands for in `format`.
fn widened(half: u32, format: BufferFormat) -> u32 {
    match format.number {
        NumberFormat::Uint => half,
        NumberFormat::Sint => i32::from(half as u16 as i16).cast_unsigned(),
        _ => half_to_float(half).to_bits(),
    }
}

#[test]
fn every_format_of_whole_dwords_stores_its_converted_halves() {
    let mut tested = 0;
    // The channels each form stores, and whether it takes the high half.
    for (store, (channels, high)) in [(1, false), (2, false), (3, false), (4, false), (1, true)]
        .into_iter()
        .enumerate()
    {
        for number in 1..128 {
            let Some(format) = BufferFormat::of(number) else {
                continue;
            };
            let scaled = matches!(format.number, NumberFormat::Uscaled | NumberFormat::Sscaled);
            let found = stored(number, store);
            let odd = format.bytes() > 4 && !format.bytes().is_multiple_of(4);
            if scaled || odd {
                let text = found.expect_err("refused").to_string();
                assert!(text.contains(&format!("format {number} ")), "{text}");
                continue;
            }
            let found = found.unwrap_or_else(|e| panic!("{number} {store}: {e}"));
            for (data, words) in cases().into_iter().zip(found) {
                let half = |channel: usize| {
                    let word = data[channel / 2];
                    match high || channel % 2 == 1 {
                        true => word >> 16,
                        false => word & 0xffff,
                    }
                };
                let wide: Vec<u32> = (0..4)
                    .map(|channel| widened(half(channel), format))
                    .collect();
                let wide = [wide[0], wide[1], wide[2], wide[3]];
                let want = expected(format, channels, wide);
                let what = format!("format {number}, store {store}, {data:08x?}");
                assert_eq!(words, want, "{what}");
                tested += 1;
            }
        }
    }
    assert!(tested > 5000, "{tested}");
}
