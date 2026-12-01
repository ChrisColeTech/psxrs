//! Coverage batch 2: lane masks as one lane's bit, compares and selects, scalar arithmetic
//! with SCC, and forward branches turned into predicates. Instruction words are built with
//! the helpers in `support`, whose layouts were checked against `llvm-mc -mcpu=bonaire`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Error, Operation, ShaderBinary, ShaderStage, ValueKind, compile};
use support::{EXEC, LITERAL, S_ENDPGM, VCC, export_x, int, sop1, sop2, sopc, sopp, v, vop1, vop2};
use support::{vop3, vopc};

const V_MOV_B32: u32 = 385;
const V_CNDMASK_B32: u32 = 256;
const S_MOV_B32: u32 = 3;
const S_MOV_B64: u32 = 4;
const S_AND_SAVEEXEC_B64: u32 = 36;
const S_BRANCH: u32 = 2;
const S_CBRANCH_SCC0: u32 = 4;
const S_CBRANCH_EXECZ: u32 = 8;

fn mov(register: u32, bits: u32) -> [u32; 2] {
    [vop1(V_MOV_B32, register, LITERAL), bits]
}

/// `v1 = a; v2 = b; v3 = c`, then `body`, then `exp param0 v3.x; s_endpgm`.
fn vertex(values: [u32; 3], body: &[u32]) -> ShaderBinary {
    let mut words = Vec::new();
    for (register, value) in (1..).zip(values) {
        words.extend_from_slice(&mov(register, value));
    }
    words.extend_from_slice(body);
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    support::binary(ShaderStage::Vertex, &words)
}

fn exported(values: [u32; 3], body: &[u32]) -> ValueKind {
    let compiled = compile(&vertex(values, body)).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let Some(Operation::Export { values, guard, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    assert_eq!(*guard, None, "the export runs for every lane");
    compiled.ir.values[values[0].expect("x").0 as usize]
        .kind
        .clone()
}

fn floats(a: f32, b: f32, c: f32, body: &[u32]) -> f32 {
    match exported([a.to_bits(), b.to_bits(), c.to_bits()], body) {
        ValueKind::Constant(bits) => f32::from_bits(bits),
        other => panic!("not folded: {other:?}"),
    }
}

/// `v_cmp_* vcc, v1, v2` then `v_cndmask_b32 v3, v1, v2`: v2 where the compare holds, else v1.
fn chosen(opcode: u32, a: u32, b: u32) -> u32 {
    let body = [vopc(opcode, v(1), 2), vop2(V_CNDMASK_B32, 3, v(1), 2)];
    match exported([a, b, 0], &body) {
        ValueKind::Constant(bits) => bits,
        other => panic!("not folded: {other:?}"),
    }
}

#[test]
fn compares_select_by_their_outcome_mask() {
    let float = |opcode: u32, a: f32, b: f32| chosen(opcode, a.to_bits(), b.to_bits());
    assert_eq!(float(1, 1.0, 2.0), 2.0_f32.to_bits(), "v_cmp_lt_f32 holds");
    assert_eq!(float(1, 2.0, 1.0), 2.0_f32.to_bits(), "and does not");
    assert_eq!(float(6, 2.0, 2.0), 2.0_f32.to_bits(), "v_cmp_ge_f32");
    // An ordered compare is false on NaN, the negated one true.
    assert!(
        f32::from_bits(float(6, f32::NAN, 1.0)).is_nan(),
        "ge keeps v1"
    );
    assert_eq!(float(9, f32::NAN, 1.0), 1.0_f32.to_bits(), "v_cmp_nge_f32");
    assert_eq!(float(13, 1.0, 2.0), 2.0_f32.to_bits(), "v_cmp_neq_f32");
    // The same words compare differently as signed and unsigned integers.
    assert_eq!(
        chosen(132, u32::MAX, 1),
        u32::MAX,
        "v_cmp_gt_i32: -1 > 1 is false"
    );
    assert_eq!(chosen(196, u32::MAX, 1), 1, "v_cmp_gt_u32: 0xffffffff > 1");
    assert_eq!(chosen(130, 7, 7), 7, "v_cmp_eq_i32");
}

#[test]
fn masks_combine_in_sgpr_pairs_and_the_long_select_names_its_mask() {
    // v_cmp_gt_i32 s[6:7], v1, v2 ; v_cmp_lt_f32 vcc, v1, v2 ; s_and_b64 s[8:9], vcc, s[6:7]
    // v_cndmask_b32 v3, v1, v2, s[8:9]
    let select = vop3(V_CNDMASK_B32, 3, [v(1), v(2), 8], [0, 0]);
    let body = [
        0xd108_0006,
        0x0002_0501,
        vopc(1, v(1), 2),
        sop2(15, 8, VCC, 6),
        select[0],
        select[1],
    ];
    // 1.0 < 2.0 as floats, but as integers 0x3f800000 > 0x40000000 is false: the AND is off.
    assert_eq!(floats(1.0, 2.0, 0.0, &body), 1.0);
    // -2.0 < -1.0, and as integers 0xc0000000 > 0xbf800000 (signed: both negative): on.
    assert_eq!(floats(-2.0, -1.0, 0.0, &body), -1.0);
    // The mask register read as an integer is refused by name.
    let words = [vopc(1, v(1), 2), sop1(S_MOV_B32, 20, VCC)];
    let error = compile(&vertex([0; 3], &words)).expect_err("a mask is not a word");
    assert!(error.to_string().contains("lane mask"), "{error}");
}

/// `if (v1 < v2) v3 = 5.0`, the way compilers write it: narrow EXEC, skip when no lane is
/// left, restore EXEC.
fn guarded_move() -> Vec<u32> {
    let mut body = vec![
        vopc(1, v(1), 2),
        sop1(S_AND_SAVEEXEC_B64, 2, VCC),
        sopp(S_CBRANCH_EXECZ, 2),
    ];
    body.extend_from_slice(&mov(3, 5.0_f32.to_bits()));
    body.push(sop1(S_MOV_B64, EXEC, 2));
    body
}

#[test]
fn an_exec_guarded_region_becomes_a_select() {
    assert_eq!(floats(1.0, 2.0, 9.0, &guarded_move()), 5.0);
    assert_eq!(floats(2.0, 1.0, 9.0, &guarded_move()), 9.0);
    // With a value the compiler cannot know, the register holds a select on the compare.
    let mut body = vec![vop1(390, 1, v(0))]; // v_cvt_f32_u32 v1, v0 (the vertex index)
    body.extend(guarded_move());
    let kind = exported([0, 2.0_f32.to_bits(), 9.0_f32.to_bits()], &body);
    assert!(matches!(kind, ValueKind::Select { .. }), "{kind:?}");
}

/// `s20 = value; if (s20 == 5) v3 = 7.0 else v3 = 9.0` with `s_cbranch_scc0` and `s_branch`.
fn if_else(value: u32) -> f32 {
    let mut body = vec![
        sop1(S_MOV_B32, 20, int(value)),
        sopc(0, 20, int(5)),
        sopp(S_CBRANCH_SCC0, 3),
    ];
    body.extend_from_slice(&mov(3, 7.0_f32.to_bits()));
    body.push(sopp(S_BRANCH, 2));
    body.extend_from_slice(&mov(3, 9.0_f32.to_bits()));
    floats(0.0, 0.0, 1.0, &body)
}

#[test]
fn forward_branches_are_if_converted_and_a_loop_with_two_entries_refused() {
    assert_eq!(if_else(5), 7.0);
    assert_eq!(if_else(4), 9.0);
    // The first branch jumps past the second nop's predecessor, into the loop the last
    // branch closes on the first nop.
    let nop = sopp(0, 0);
    let body = [
        sopp(S_CBRANCH_SCC0, 1),
        nop,
        nop,
        sopp(S_CBRANCH_SCC0, 0xfffd),
    ];
    let error = compile(&vertex([0; 3], &body)).expect_err("an irreducible loop");
    assert!(
        matches!(
            error,
            Error::Decode {
                field: "branch",
                ..
            }
        ),
        "{error}"
    );
    assert!(error.to_string().contains("irreducible"), "{error}");
}

#[test]
fn a_pixel_whose_lane_is_off_at_a_valid_mask_export_is_discarded() {
    let mut words = Vec::new();
    for (register, value) in [(1, 1.0_f32), (2, 2.0), (3, 0.5)] {
        words.extend_from_slice(&mov(register, value.to_bits()));
    }
    // v_cmpx_gt_f32 vcc, v1, v2 ; exp mrt0 v3, v3, v3, v3 done vm
    words.extend_from_slice(&[vopc(20, v(1), 2), 0xf800_180f, 0x0303_0303, S_ENDPGM]);
    let compiled = compile(&support::binary(ShaderStage::Pixel, &words)).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv));
    let [
        Operation::Discard { unless },
        Operation::Export { guard: None, .. },
        Operation::End,
    ] = compiled.ir.block.as_slice()
    else {
        panic!("{:?}", compiled.ir.block);
    };
    // 1.0 > 2.0 is false: this lane left EXEC.
    let kind = &compiled.ir.values[unless.0 as usize].kind;
    assert_eq!(*kind, ValueKind::Flag(false));
}

#[test]
fn scalar_arithmetic_carries_through_scc() {
    // s20 = 0xffffffff; s21 = 1; s_add_u32 s20, s20, s21 (carry); s22 = 5; s23 = 7;
    // s_addc_u32 s22, s22, s23; v_mov_b32 v3, s22
    let body = [
        sop1(S_MOV_B32, 20, int(0) + 65), // the inline constant -1
        sop1(S_MOV_B32, 21, int(1)),
        sop2(0, 20, 20, 21),
        sop1(S_MOV_B32, 22, int(5)),
        sop1(S_MOV_B32, 23, int(7)),
        sop2(4, 22, 22, 23),
        vop1(V_MOV_B32, 3, 22),
    ];
    assert_eq!(exported([0; 3], &body), ValueKind::Constant(13));
    // Without the carry: s20 = 1 + 1.
    let mut plain = body;
    plain[0] = sop1(S_MOV_B32, 20, int(1));
    assert_eq!(exported([0; 3], &plain), ValueKind::Constant(12));
}
