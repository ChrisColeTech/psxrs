//! `buffer_store_format_*` through a V# in a table the user data points to (GTA VI's
//! `shaders.rpf@8c0e2d3`: `s_load_dwordx4 s[0:3], s[2:3], 0`, then `buffer_store_format_x v1,
//! v0, s[0:3], 0 idxen`). The module is compiled for the words the dispatch finds there
//! (`ShaderRegisters::store_formats`) and records them (`Program::built_formats`); each
//! store's dwords, evaluated from the IR, are the conversions written out from their
//! definitions (`gfx10_support/store_reference.rs`), as for a V# in user data
//! (`gfx10_store_formats`). `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::store_reference::{cases, expected};
use shader::gfx10::{BufferFormat, NumberFormat};
use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchModule, DispatchSize, Generation,
    MemoryRange, Operation, Program, ShaderBinary, ShaderRegisters, ShaderStage, TexelAtomic,
    ValueId, ValueKind, compile_dispatch,
};

/// s_load_dwordx4 s[8:11], s[0:1], 0; v_lshl_add_u32 v4, s6, 6, v0; v_mov_b32 v0..v3, s2..s5;
/// s_waitcnt lgkmcnt(0); then the store, s_endpgm, s_code_end.
const FILL: [u32; 9] = [
    0xf408_0200,
    0xfa00_0000,
    0xd746_0004,
    0x0401_0c06,
    0x7e00_0202,
    0x7e02_0203,
    0x7e04_0204,
    0x7e06_0205,
    0xbf8c_c07f,
];
/// buffer_store_format_x, _xy, _xyz, _xyzw v[0:3], v4, s[8:11], 0 idxen.
const STORES: [u32; 4] = [0xe010_2000, 0xe014_2000, 0xe018_2000, 0xe01c_2000];
const STORE_HIGH: u32 = 0x8002_0004;
const END: [u32; 2] = [0xbf81_0000, 0xbf9f_0000];
/// Six user words and group x.
const RESOURCES: u32 = 6 << 1 | 1 << 7;
const TABLE: u32 = 0x2000;
/// A V# of 64 records of 16 bytes at 0x1000.
const HIGH: u32 = 16 << 16;
const SWIZZLE: u32 = 1 << 31;

const fn control(format: u32) -> u32 {
    format << 12 | 0xfac
}

fn binary(channels: usize, formats: &[(usize, [u32; 2])], data: [u32; 4]) -> ShaderBinary {
    let user = vec![TABLE, 0, data[0], data[1], data[2], data[3]];
    let mut registers = ShaderRegisters::compute(user);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    registers.store_formats = formats.to_vec();
    let words = [&FILL[..], &[STORES[channels - 1], STORE_HIGH], &END[..]].concat();
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The table's memory: the V# at `TABLE`, with `high` and `control` as its words 1 and 3.
fn table(high: u32, control: u32) -> impl FnMut(u64) -> Option<u32> {
    move |address| match address.checked_sub(u64::from(TABLE)) {
        Some(0) => Some(0x1000),
        Some(4) => Some(high),
        Some(8) => Some(64),
        Some(12) => Some(control),
        _ => None,
    }
}

/// The module the dispatch runner ends with (`gpu` `dispatch/program.rs`): compiled for words
/// of 0, then for the words that module found in the table.
fn module_for(channels: usize, control: u32) -> Result<DispatchModule, shader::Error> {
    let first = compile_dispatch(&binary(channels, &[], [0; 4]))?;
    let user = binary(channels, &[], [0; 4]).registers.user_sgprs;
    let formats = first.store_formats(&user, &mut table(HIGH, control))?;
    if first.compiled_for(&formats) {
        return Ok(first);
    }
    let module = compile_dispatch(&binary(channels, &formats, [0; 4]))?;
    assert!(module.compiled_for(&formats), "{formats:x?}");
    Ok(module)
}

/// A stored value, from user data and constants.
fn word(program: &Program, user: &[u32], id: ValueId) -> u32 {
    let at = |id| word(program, user, id);
    match &program.values[id.0 as usize].kind {
        ValueKind::Constant(value) => *value,
        ValueKind::Flag(value) => u32::from(*value),
        ValueKind::UserData(index) => user[usize::from(*index)],
        // The first thread of the first group: record 0, byte 0 (the V#'s stride, a table word,
        // only multiplies the record's number).
        ValueKind::Input(_) | ValueKind::TableWord(_) => 0,
        ValueKind::Unary { op, value } => op.evaluate(at(*value)).expect("exact"),
        ValueKind::Binary { op, left, right } => op.evaluate(at(*left), at(*right)).expect("exact"),
        ValueKind::Compare {
            domain,
            mask,
            left,
            right,
        } => u32::from(domain.compare(*mask, at(*left), at(*right))),
        ValueKind::Logic { op, left, right } => {
            u32::from(op.evaluate(at(*left) != 0, at(*right) != 0))
        }
        ValueKind::LogicNot { value } => u32::from(at(*value) == 0),
        ValueKind::Select {
            condition,
            if_true,
            if_false,
        } => at([*if_false, *if_true][usize::from(at(*condition) != 0)]),
        other => panic!("{other:?}"),
    }
}

/// The dwords `module` stores for each case's registers.
fn stored(module: &DispatchModule, channels: usize) -> Vec<Vec<u32>> {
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
        let user = binary(channels, &[], data).registers.user_sgprs;
        values.iter().map(|id| word(program, &user, *id)).collect()
    });
    each.collect()
}

#[test]
fn every_format_of_whole_dwords_stores_its_converted_components() {
    let mut tested = 0;
    for number in 0..128 {
        let format = BufferFormat::of(number);
        let scaled = format
            .is_some_and(|it| matches!(it.number, NumberFormat::Uscaled | NumberFormat::Sscaled));
        // Whole dwords, or an element under a dword (two masked updates, `part.rs`).
        let whole = format.is_some_and(|it| it.bytes() < 4 || it.bytes().is_multiple_of(4));
        for channels in 1..=4 {
            let found = module_for(channels, control(number));
            let Some(format) = format.filter(|_| whole && !scaled) else {
                if number == 0 {
                    // An invalid format stores the registers as dwords.
                    let module = found.expect("compiles");
                    for (data, words) in cases().into_iter().zip(stored(&module, channels)) {
                        assert_eq!(words, data[..channels]);
                    }
                    continue;
                }
                let text = found.err().map(|it| it.to_string()).unwrap_or_default();
                assert!(text.contains(&format!("format {number} ")), "{text}");
                continue;
            };
            let module = found.unwrap_or_else(|e| panic!("{number} {channels}: {e}"));
            for (data, words) in cases().into_iter().zip(stored(&module, channels)) {
                let what = format!("format {number}, {channels} channels, {data:08x?}");
                assert_eq!(words, expected(format, channels, data), "{what}");
                tested += 1;
            }
        }
    }
    assert!(tested > 5000, "{tested}");
}

/// The module records the store and the words it was compiled for; another table's format
/// needs another module; a swizzled V# is refused by number.
#[test]
fn the_module_is_compiled_for_the_tables_words() {
    let module = module_for(4, control(77)).expect("compiles");
    let [record] = module.program().built_formats.as_slice() else {
        panic!("{:?}", module.program().built_formats);
    };
    assert_eq!(record.words, [0, control(77)]);
    assert!(module.program().requires.is_empty());
    let user = binary(4, &[], [0; 4]).registers.user_sgprs;
    let other = module.store_formats(&user, &mut table(HIGH, control(71)));
    assert!(!module.compiled_for(&other.expect("found")));
    let same = module.store_formats(&user, &mut table(HIGH | 0x1234, control(77)));
    assert!(module.compiled_for(&same.expect("found")));
    let swizzled = binary(4, &[(record.offset, [SWIZZLE, control(77)])], [0; 4]);
    let text = compile_dispatch(&swizzled)
        .expect_err("refused")
        .to_string();
    assert!(text.contains("format 77 "), "{text}");
}

/// The dispatch's check takes the module, reading the V# from the table, and `spirv-val`
/// passes it.
#[test]
fn the_check_takes_it_and_spirv_val_passes() {
    for number in [20, 77] {
        let module = module_for(4, control(number)).expect("compiles");
        let [buffer] = module.resources().buffers.as_slice() else {
            panic!("{:?}", module.resources().buffers);
        };
        let range = MemoryRange {
            address: 0x1000,
            bytes: 64 * 16,
        };
        let bindings = [BoundMemory {
            binding: buffer.binding,
            range,
        }];
        let others = support::dispatch::nothing_else();
        let user = binary(4, &[], [1, 2, 3, 4]).registers.user_sgprs;
        let dispatch = DispatchMemory {
            first_group: [0; 3],
            size: DispatchSize::Groups([1; 3]),
            user_data: &user,
            bindings: &bindings,
            others: &others,
        };
        let mut read = table(HIGH, control(number));
        let approved = module.check(&dispatch, &mut read).expect("checked");
        let words = approved.run(|inputs| inputs.spirv.to_vec());
        if let Some(Err(message)) = support::validate(&words) {
            panic!("format {number}: {message}");
        }
    }
}

/// A V# loaded at run time (`s_buffer_load_dwordx4 s[8:11], s[0:3], s12` at the first lane's
/// v0) is refused by name.
#[test]
fn a_v_sharp_loaded_at_run_time_is_refused() {
    let words = [
        0x7e18_0500, // v_readfirstlane_b32 s12, v0
        0xf428_0200, // s_buffer_load_dwordx4 s[8:11], s[0:3], s12
        0x1800_0000,
        0x7e08_0300, // v_mov_b32 v4, v0
        0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
        STORES[0],
        STORE_HIGH,
        END[0],
        END[1],
    ];
    let mut registers = ShaderRegisters::compute(vec![0x1000, HIGH, 64, control(20)]);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, 4 << 1).expect("entry"));
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    let text = compile_dispatch(&binary).expect_err("refused").to_string();
    assert!(text.contains("loaded at run time"), "{text}");
}
