//! SMRD literals on gfx7 are dword offsets, including on the buffer forms.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    Error, Generation, Operand, ShaderBinary, WordPath, compile_lane, compile_wave, disassemble,
    dispatch_reads,
};
use support::lane_programs::{RESOURCES, TABLE_LOAD, TABLE_RESOURCES, binary};
use support::wave_programs::buffer;
use support::{S_ENDPGM, bytes, spirv_val};

// s_buffer_load_dwordx4 s[8:11], s[4:7], <literal>
const LOAD: u32 = 0xc284_04ff;

#[test]
fn only_the_literal_form_consumes_an_extra_word() {
    let words = [
        0xc000_83ff, // s_load_dword s1, s[2:3], 255
        0xc000_82ff, // s_load_dword s1, s[2:3], 256
        0x100,
        0xc284_0409, // s_buffer_load_dwordx4 s[8:11], s[4:7], s9
        LOAD,
        0x101,
        S_ENDPGM,
    ];
    let decoded = disassemble(Generation::Gfx7, &bytes(&words)).expect("SMRD stream");
    let positions: Vec<_> = decoded.iter().map(|i| (i.offset, i.dwords)).collect();
    assert_eq!(positions, [(0, 1), (4, 2), (12, 1), (16, 2), (24, 1)]);
    assert_eq!(decoded[0].sources[1], Operand::Constant(255));
    assert_eq!(decoded[1].sources[1], Operand::Constant(256));
    assert_eq!(decoded[2].sources[1], Operand::Sgpr(9));
    assert_eq!(decoded[3].mnemonic(), "s_buffer_load_dwordx4");
    assert_eq!(decoded[3].destination, Operand::Sgpr(8));
    assert_eq!(
        decoded[3].sources[..2],
        [Operand::Sgpr(4), Operand::Constant(257)]
    );
    assert_eq!(decoded[4].mnemonic(), "s_endpgm");
}

#[test]
fn a_non_load_does_not_borrow_the_next_instruction() {
    let code = bytes(&[0xc7c0_00ff, S_ENDPGM]);
    let decoded = disassemble(Generation::Gfx7, &code).expect("cache invalidate");
    assert_eq!(decoded[0].mnemonic(), "s_dcache_inv");
    assert_eq!(decoded[1].offset, 4);
}

#[test]
fn missing_extension_points_to_the_missing_dword() {
    let code = bytes(&[0xc000_83ff, LOAD]);
    assert!(matches!(
        disassemble(Generation::Gfx7, &code),
        Err(Error::Decode {
            offset: 8,
            field: "literal constant",
            ..
        })
    ));
}

#[test]
fn a_wide_load_cannot_wrap_its_byte_offsets() {
    let last = 0x3fff_fffc;
    disassemble(Generation::Gfx7, &bytes(&[LOAD, last])).expect("last four dwords");
    for start in [last + 1, u32::MAX] {
        let error = disassemble(Generation::Gfx7, &bytes(&[LOAD, start])).expect_err("wrap");
        assert!(error.to_string().contains("SMRD"), "{error}");
    }
}

#[test]
fn a_descriptor_loaded_by_literal_keeps_the_full_dword_index() {
    let mut code = vec![0xc088_0cff, 0x101]; // s_load_dwordx4 s[16:19], s[12:13], 257
    code.extend_from_slice(&TABLE_LOAD[1..]);
    let program = binary(&code, vec![0; 14], TABLE_RESOURCES, [64, 1, 1]);
    let reads = dispatch_reads(&program, TABLE_RESOURCES).expect("table loads");
    let path = WordPath::user_data(12).behind(257);
    assert!(reads.iter().any(|read| read.path.as_ref() == Some(&path)));
}

// Each lane stores the last dword of the four, so its address survives dead-code removal.
fn program(load: &[u32]) -> ShaderBinary {
    let mut code = load.to_vec();
    code.extend([
        0xbf8c_007f, // s_waitcnt lgkmcnt(0)
        0x7e02_020b, // v_mov_b32 v1, s11
        0x3406_0082, // v_lshlrev_b32 v3, 2, v0
        0xe070_1000, // buffer_store_dword v1, v3, s[0:3], 0 offen
        0x8000_0103,
        S_ENDPGM,
    ]);
    let mut user = buffer(0x1000_0000, 256);
    user.extend(buffer(0x2000_0000, 4096));
    binary(&code, user, RESOURCES, [64, 1, 1])
}

#[test]
fn lane_and_wave_agree_with_the_short_form_and_accept_a_larger_offset() {
    let short = program(&[0xc284_05ff]);
    let extended = program(&[LOAD, 255]);
    let lane = |binary: &ShaderBinary| compile_lane(binary).expect("lane");
    let wave = |binary: &ShaderBinary| compile_wave(binary, RESOURCES).expect("wave");
    assert_eq!(lane(&short).program(), lane(&extended).program());
    assert_eq!(wave(&short).spirv, wave(&extended).spirv);

    let large = program(&[LOAD, 257]);
    let module = lane(&large);
    let reach = module.constant_reach();
    assert_eq!(reach.len(), 1);
    assert_eq!(reach[0].1, 261, "reads dwords 257 through 260");
    spirv_val(module.words_to_validate());
    let wave = wave(&large);
    spirv_val(&wave.spirv);
    // The wave addresses bytes, not dwords. Check the emitted offset even
    // when the literal is too large to cross-check against a short encoding.
    let module = rspirv::dr::load_words(&wave.spirv).expect("wave module");
    assert!(module.types_global_values.iter().any(|instruction| {
        instruction.class.opcode == rspirv::spirv::Op::Constant
            && instruction.operands == [rspirv::dr::Operand::LiteralBit32(1028)]
    }));
}
