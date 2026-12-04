#![allow(clippy::expect_used)]

//! Flag liveness (LIFT-SPEED item 1): which flag records are worked out, kept, or dropped.

use translator::{EmitOptions, decode_function, emit_chunks};

fn emitted(bytes: &[u8], exact_flags: bool) -> String {
    let end = 0x3000 + bytes.len() as u64;
    let function = decode_function("flags", bytes, 0x3000, end).expect("decode");
    let options = EmitOptions {
        exact_flags,
        ..EmitOptions::default()
    };
    emit_chunks(&[function], &options)
        .expect("emit")
        .remove(0)
        .c
}

#[test]
fn a_record_nobody_reads_is_dropped_and_a_full_redefinition_skips_the_old_flags() {
    // add eax,1; cmp eax,5; je +0; ret
    let c = emitted(
        &[0x83, 0xc0, 0x01, 0x83, 0xf8, 0x05, 0x74, 0x00, 0xc3],
        false,
    );
    assert!(c.contains("lx_flags_none(&F,LX_ADD,32"), "{c}");
    assert!(c.contains("lx_flags_new(&F,LX_SUB,32"), "{c}");
    assert!(c.contains("lx_cond(&F,LX_E)"), "{c}");
    // The return publishes no flag under the ABI.
    assert!(
        c.contains("c->rflags=F.old|2;c->rip=0x3008ull;c->rip=t;"),
        "{c}"
    );
}

#[test]
fn the_exact_mode_publishes_every_flag_at_calls_and_returns() {
    // add eax,1; cmp eax,5; je +0; xor ecx,ecx; ret
    let bytes = [
        0x83, 0xc0, 0x01, 0x83, 0xf8, 0x05, 0x74, 0x00, 0x31, 0xc9, 0xc3,
    ];
    let c = emitted(&bytes, true);
    assert!(c.contains("lx_flags_none(&F,LX_ADD,32"), "{c}");
    assert!(c.contains("lx_flags_new(&F,LX_SUB,32"), "{c}");
    // xor leaves AF as it was, and the return publishes it.
    assert!(c.contains("lx_flags(&F,LX_LOGIC,32"), "{c}");
    assert!(c.contains("c->rflags=lx_materialize(&F);"), "{c}");
    let abi = emitted(&bytes, false);
    assert!(abi.contains("lx_flags_none(&F,LX_LOGIC,32"), "{abi}");
}

#[test]
fn a_partial_definition_keeps_the_flags_it_leaves_when_they_are_read() {
    // cmp eax,ebx; inc ecx; jb +0; ret   (jb reads only the CF inc leaves: cmp's record stays)
    let c = emitted(&[0x39, 0xd8, 0xff, 0xc1, 0x72, 0x00, 0xc3], false);
    assert!(c.contains("lx_flags_new(&F,LX_SUB,32"), "{c}");
    assert!(c.contains("lx_flags_none(&F,LX_ADD,32"), "{c}");
    // cmp eax,ebx; inc ecx; jbe +0; ret   (jbe reads inc's ZF and cmp's CF)
    let c = emitted(&[0x39, 0xd8, 0xff, 0xc1, 0x76, 0x00, 0xc3], false);
    assert!(c.contains("lx_flags_new(&F,LX_SUB,32"), "{c}");
    assert!(c.contains("lx_flags(&F,LX_ADD,32"), "{c}");
}

#[test]
fn a_loop_keeps_what_its_back_edge_reads() {
    // top: dec ecx; jne top; ret
    let c = emitted(&[0xff, 0xc9, 0x75, 0xfc, 0xc3], false);
    // dec leaves CF; nothing reads it, so the old flags need not be worked out.
    assert!(c.contains("lx_flags_new(&F,LX_SUB,32"), "{c}");
    assert!(c.contains("lx_cond(&F,LX_NE)"), "{c}");
}

#[test]
fn a_flag_reader_the_pass_does_not_know_keeps_everything() {
    // inc eax; pushfq; ret   (pushfq reads every flag, so inc must work out the CF it leaves)
    let c = emitted(&[0xff, 0xc0, 0x9c, 0xc3], false);
    assert!(c.contains("lx_flags(&F,LX_ADD,32"), "{c}");
}
