//! `buffer_store_format_*` in a dispatch, with GTA VI's fill (`94382e5b` = `eboot.bin@a3f4130`):
//! each thread stores s[4:7] at record `group x * 64 + thread x` of the V# in s[0:3].
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchModule, DispatchSize, Generation,
    MemoryRange, ShaderBinary, ShaderRegisters, ShaderStage, UserWord, compile, compile_dispatch,
};

const FILL: [u32; 10] = [
    0xd746_0004, // v_lshl_add_u32 v4, s8, 6, v0
    0x0401_0c08,
    0x7e00_0204, // v_mov_b32 v0, s4 ... v3, s7
    0x7e02_0205,
    0x7e04_0206,
    0x7e06_0207,
    0xe01c_2000, // buffer_store_format_xyzw v[0:3], v4, s[0:3], 0 idxen
    0x8000_0004,
    0xbf81_0000, // s_endpgm
    0xbf9f_0000, // s_code_end
];
/// Eight user words and group x: COMPUTE_PGM_RSRC2 with USER_SGPR 8 and TGID_X_EN.
const RESOURCES: u32 = 8 << 1 | 1 << 7;
/// A V# of 16-byte records, and its fourth word with format `format`.
const HIGH: u32 = 16 << 16;
const fn control(format: u32) -> u32 {
    format << 12 | 0xfac
}

fn fill(format: u32) -> ShaderBinary {
    let user = vec![0x1000, HIGH, 64, control(format), 1, 2, 3, 4];
    let mut registers = ShaderRegisters::compute(user);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: FILL.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The module's words for one group, through the check with the V# as it is: 64 records of
/// 16 bytes at 0x1000, which one group of 64 threads fills exactly.
fn checked(module: &DispatchModule, user_data: &[u32]) -> Vec<u32> {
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
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data,
        bindings: &bindings,
        others: &others,
    };
    let approved = module
        .check(&dispatch, &mut |_| None)
        .expect("a checked dispatch");
    approved.run(|inputs| inputs.spirv.to_vec())
}

/// Four 32-bit components store the registers' bits: the module is the dword store's, and it
/// was compiled for the V#'s format and no swizzle.
#[test]
fn a_format_of_four_words_stores_the_registers_as_they_are() {
    for format in [75, 76, 77] {
        let module = compile_dispatch(&fill(format)).expect("compiles");
        let requires = &module.program().requires;
        let control = UserWord {
            index: 3,
            mask: u32::MAX,
            value: control(format),
        };
        assert!(requires.contains(&control), "{requires:?}");
        assert!(
            requires
                .iter()
                .any(|word| word.index == 1 && word.mask == 1 << 31)
        );
        let words = checked(&module, &fill(format).registers.user_sgprs);
        if let Some(Err(message)) = support::validate(&words) {
            panic!("{message}");
        }
    }
    // Another dispatch's words: the same format holds, another one doesn't.
    let module = compile_dispatch(&fill(77)).expect("compiles");
    let mut other = vec![0x2000, HIGH, 128, control(77), 0, 0, 0, 0];
    assert!(
        module
            .program()
            .requires
            .iter()
            .all(|word| word.holds(&other))
    );
    other[3] = control(71);
    assert!(
        !module
            .program()
            .requires
            .iter()
            .all(|word| word.holds(&other))
    );
}

/// Every format with a rule (`gfx10_store_formats` checks the dwords) passes the dispatch's
/// check and `spirv-val`, the live stop's format 20 among them.
#[test]
fn every_format_with_a_rule_passes_its_check_and_spirv_val() {
    let mut passed = 0;
    for format in 0..128 {
        let Ok(module) = compile_dispatch(&fill(format)) else {
            continue;
        };
        let words = checked(&module, &fill(format).registers.user_sgprs);
        if let Some(Err(message)) = support::validate(&words) {
            panic!("format {format}: {message}");
        }
        passed += 1;
    }
    // 0, the formats of whole dwords but the scaled ones (36), and the 13 of an element under a
    // dword (8, 16 and 8_8 bits: two masked updates, `gfx10_part_stores`) but the scaled ones.
    assert_eq!(passed, 50);
}

/// Any other format, and a store outside a dispatch, is refused by name.
#[test]
fn other_formats_are_refused_by_number() {
    // 16_16_16_16 USCALED, and 8 USCALED (an element under a dword, a scaled number).
    for format in [67, 3] {
        let error = compile_dispatch(&fill(format))
            .expect_err("refused")
            .to_string();
        assert!(error.contains(&format!("format {format} ")), "{error}");
    }
    let error = compile(&fill(77)).expect_err("refused").to_string();
    assert!(error.contains("compile_dispatch"), "{error}");
}
