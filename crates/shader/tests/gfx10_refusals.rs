//! What the gfx10 decoder does not read is refused by name, with its word offset. Except
//! where a comment says otherwise, `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

use shader::gfx10::WaveSize;
use shader::{
    Error, Generation, ShaderBinary, ShaderRegisters, ShaderStage, decode, disassemble_gfx10,
    parse_fetch_shader,
};

const S_NOP: u32 = 0xbf80_0000;

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// Decodes `words` after an `s_nop`, so the refused instruction is word 1.
fn refusal(words: &[u32]) -> (&'static str, String) {
    let code = bytes(&[&[S_NOP], words].concat());
    match disassemble_gfx10(WaveSize::Wave64, &code) {
        Err(Error::Decode {
            generation: Generation::Gfx10,
            offset: 4,
            field,
            reason,
        }) => {
            assert!(reason.ends_with("(word 0x1)"), "{reason}");
            (field, reason)
        }
        other => panic!("{words:08x?}: {other:?}"),
    }
}

fn check(cases: &[(&[u32], &str, &str)]) {
    for (words, field, part) in cases {
        let (found, reason) = refusal(words);
        assert_eq!(&found, field, "{reason}");
        assert!(reason.contains(part), "{reason}");
    }
}

#[test]
fn classes_and_opcodes_outside_the_table() {
    check(&[
        // s_cmovk_i32 s1, 5: SOPK is read, this opcode isn't
        (&[0xb101_0005], "SOPK opcode", "2"),
        // v_pk_mad_i16 v1, v2, v3, v4: VOP3P is read, this opcode isn't
        (&[0xcc00_4001, 0x1c12_0702], "VOP3P opcode", "opcode 0x0"),
        // tbuffer_store_format_x v4, off, s[8:11], 0: MTBUF is read, the stores aren't
        (&[0xe80c_0000, 0x8002_0400], "MTBUF opcode", "opcode 0x4"),
        // ds_append v1: DS is read, this opcode isn't
        (&[0xd8f8_0000, 0x0100_0000], "DS opcode", "0x3e"),
        // ds_write_b32 v1, v0 gds
        (
            &[0xd836_0000, 0x0000_0001],
            "shared memory",
            "global data share",
        ),
        // tbuffer_load_format_d16_x v1, v2, s[0:3], 0 format:[BUF_FMT_32_FLOAT] idxen: the
        // opcode's bit 3 is bit 21 of the second dword
        (&[0xe8b0_2000, 0x8020_0102], "MTBUF opcode", "opcode 0x8"),
        // v_mul_hi_u32_u24_e32 v1, v2, v3
        (&[0x1802_0702], "VOP2 opcode", "0xc"),
        // Not from llvm-mc: VOPC opcode 0x89 in VOP3 form, then v_mul_lo_u32 renumbered to one
        // past the VOP1 opcodes. Both are named by their VOP3 numbers.
        (&[0xd489_0003, 0x0202_0501], "VOP3 opcode", "0x89"),
        (&[0xd600_0003, 0x0202_0501], "VOP3 opcode", "0x200"),
        // gfx7's v_mad_f32 v3, v1, 2.0, -1.0: VOP3 has another prefix on gfx10.
        (
            &[0xd282_0003, 0x03cd_e901],
            "instruction class",
            "unassigned prefix",
        ),
    ]);
}

#[test]
fn forms_outside_the_table() {
    check(&[
        // Not from llvm-mc: v_mov_b32_dpp v1, v2 with pattern 0x130 (gfx9's wave_shl:1), which
        // gfx10 doesn't assign
        (&[0x7e02_02fa, 0xff01_3002], "DPP", "0x130 is not assigned"),
        // Not from llvm-mc (it has no gfx10 compare in DPP form): v_cmp_eq_u32 vcc, v2, v3 with
        // a DPP16 dword, quad_perm:[0,1,2,3]
        (&[0x7d84_06fa, 0xff00_e402], "encoding form", "in DPP form"),
        // v_mov_b32_dpp v1, v2 dpp8:[0,1,2,3,4,5,6,7]
        (&[0x7e02_02e9, 0xfac6_8802], "DPP", "233"),
        // v_add_f32_e64 v1, v2, v3
        (
            &[0xd503_0001, 0x0202_0702],
            "encoding form",
            "v_add_f32 in VOP3",
        ),
        // v_mac_f32 has no SDWA form on gfx10; the words are v_mul_f32_sdwa's, renumbered.
        (
            &[0x3e14_06f9, 0x8606_0630],
            "encoding form",
            "v_mac_f32 in SDWA",
        ),
        // Not from llvm-mc: v_add_nc_u32_sdwa v1, v2, v3 with a byte as its first source and
        // that source's unassigned bit (22) set in place of its sign extension (19).
        (&[0x4a02_06f9, 0x0640_1602], "reserved bits", "SDWA"),
        // s_mov_b64 s[2:3], 0x80001234: zero- or sign-extended by the operation
        (&[0xbe82_04ff, 0x8000_1234], "operand", "bit 31 set"),
    ]);
}

#[test]
fn flags_and_fields_outside_the_table() {
    check(&[
        // image_get_resinfo v3, v4, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D a16: a level has no
        // 16-bit form
        (
            &[0xf038_0100, 0x4000_0304],
            "address registers",
            "16-bit addresses",
        ),
        // image_load v[3:4], v4, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D tfe
        (&[0xf001_0100, 0x0000_0304], "image flags", "tfe"),
        // Exports to targets 10 and 17, which no hardware target is (mrtz and null, 8 and 9,
        // are read: `gfx10_depth_export`).
        (&[0xf800_00af, 0x0403_0201], "export target", "10"),
        (&[0xf800_011f, 0x0403_0201], "export target", "17"),
        // Below, words no assembler writes. A buffer load with tfe:
        (&[0xe030_1000, 0x8080_0001], "buffer flags", "tfe"),
        // the volume sample of the decode tests as a 1D one, which has no second address dword:
        (
            &[0xf280_3a82, 0x0162_0009, 0x1e03],
            "address registers",
            "1 address dwords",
        ),
        // v_mul_hi_u32 with a negated source:
        (&[0xd56a_0001, 0x2202_0702], "modifiers", "v_mul_hi_u32"),
        // v_lshl_or_b32 v19 with a clamp:
        (&[0xd76f_8013, 0x041d_070f], "modifiers", "result"),
        // an export to target 17:
        (&[0xf800_0111, 0x0403_0201], "export target", "17"),
        // s_cselect_b64 s[1:2]: a pair starts at an even register:
        (&[0x8581_0604], "operand", "operand 1"),
        // image_sample into v[254:256]:
        (&[0xf080_0708, 0x0162_fe04], "operand", "operand 510"),
    ]);
}

#[test]
fn a_truncated_instruction_names_its_missing_word() {
    for (words, field) in [
        (&[0x4000_0305][..], "literal constant"),
        (&[0xf080_0708][..], "instruction"),
        (&[0xf280_3a92, 0x0162_0009][..], "instruction"),
    ] {
        let error = disassemble_gfx10(WaveSize::Wave64, &bytes(words));
        let end = 4 * words.len();
        assert!(
            matches!(&error, Err(Error::Decode { offset, field: found, .. })
                if *offset == end && *found == field),
            "{error:?}"
        );
    }
}

/// The translator takes only the instructions that have a lowering rule. Only a vertex
/// program's prologue, which isn't lowered, has `s_lshr_b64 s[0:1], s[2:3], s4`.
#[test]
fn an_instruction_without_a_lowering_rule_is_not_translated() {
    let code = bytes(&[S_NOP, 0x9080_0402, 0xbf81_0000]);
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: code.clone(),
        registers: ShaderRegisters::compute(vec![0; 16]),
    };
    let error = decode(&binary).expect_err("no rule").to_string();
    assert!(error.contains("field translation: s_lshr_b64"), "{error}");
    assert!(error.ends_with("(word 0x1)"), "{error}");
    assert!(parse_fetch_shader(Generation::Gfx10, &code).is_err());
}
