#![allow(clippy::expect_used)]

use translator::{EmitOptions, decode_function, emit_chunks, instruction_support};

fn emitted(bytes: &[u8]) -> String {
    let function = decode_function("extension", bytes, 0x7000, 0x7000 + bytes.len() as u64)
        .expect("decode extension instruction");
    emit_chunks(&[function], &EmitOptions::default())
        .expect("emit extension instruction")
        .remove(0)
        .c
}

#[test]
fn sign_extension_flag_byte_and_fence_instructions_lower() {
    // cdqe (REX.W + 98): sign extend eax into rax
    let cdqe = emitted(&[0x48, 0x98, 0xc3]);
    assert!(
        cdqe.contains("r0=(uint64_t)(int64_t)(int32_t)(uint32_t)r0;"),
        "{cdqe}"
    );
    // cwde (98): sign extend ax into eax
    let cwde = emitted(&[0x98, 0xc3]);
    assert!(
        cwde.contains("r0=(uint32_t)(int32_t)(int16_t)r0;"),
        "{cwde}"
    );
    // lahf then sahf
    let flag_byte = emitted(&[0x9f, 0x9e, 0xc3]);
    assert!(
        flag_byte.contains("r0=(r0&~0xff00ull)|(((q&0xd5)|2)<<8);"),
        "{flag_byte}"
    );
    assert!(
        flag_byte.contains("F.old=(lx_materialize(&F)&~0xd5ull)|((r0>>8)&0xd5);"),
        "{flag_byte}"
    );
    // lfence (0f ae /5) stays an ordering barrier
    let fence = emitted(&[0x0f, 0xae, 0xe8, 0xc3]);
    assert!(
        fence.contains("__atomic_thread_fence(__ATOMIC_SEQ_CST);"),
        "{fence}"
    );
}

#[test]
fn x87_partial_remainders_use_the_documented_rounding_modes() {
    // fprem1 (round-to-nearest remainder) and fprem (truncating remainder)
    let fprem1 = emitted(&[0xd9, 0xf5, 0xc3]);
    assert!(fprem1.contains("lx_x87_remainder(c,1);"), "{fprem1}");
    let fprem = emitted(&[0xd9, 0xf8, 0xc3]);
    assert!(fprem.contains("lx_x87_remainder(c,0);"), "{fprem}");
    // The helper runs the matching instruction, or on other targets the matching C function,
    // and both replace C0 to C3.
    let header = translator::runtime_header();
    for text in [
        "if(nearest)__asm__ volatile(\"fprem1\\n",
        "else __asm__ volatile(\"fprem\\n",
        "lx_f80_rem(lx_x87_get(c,0),lx_x87_get(c,1),lx_x87_rc(c),nearest,&st,&q3)",
    ] {
        assert!(header.contains(text), "{text}");
    }
    assert_eq!(header.matches("(c->x87.status&~0x4700)|").count(), 2);
    // fsincos leaves the cosine on top and the sine below it
    let fsincos = emitted(&[0xd9, 0xfb, 0xc3]);
    assert!(fsincos.contains("lx_x87_sine(c,1);"), "{fsincos}");
    assert!(header.contains("lx_x87_set(c,0,sine);if(both)lx_x87_push(c,cosine);"));
    let fsin = emitted(&[0xd9, 0xfe, 0xc3]);
    assert!(fsin.contains("lx_x87_sine(c,0);"), "{fsin}");
    // fnsave (dd /6) writes the 108-byte image and resets; frstor (dd /4) loads it
    let fnsave = emitted(&[0xdd, 0x30, 0x00, 0x10, 0x00, 0x00, 0xc3]);
    assert!(fnsave.contains("lx_x87_state(c,"), "{fnsave}");
}

#[test]
fn segment_queries_translate_and_privileged_descriptor_loads_trap() {
    // xlatb: AL := [RBX + AL]
    let xlatb = emitted(&[0xd7, 0xc3]);
    assert!(
        xlatb.contains("r0=(r0&~0xffull)|lx_load(c,r3+(r0&0xff),1);"),
        "{xlatb}"
    );
    // sldt (0f 00 /0) and str (0f 00 /1) store the flat zero selector
    let sldt = emitted(&[0x0f, 0x00, 0xc0, 0xc3]);
    assert!(sldt.contains("r0=(0)&lx_mask(32);"), "{sldt}");
    let str_ = emitted(&[0x0f, 0x00, 0xc8, 0xc3]);
    assert!(str_.contains("r0=(0)&lx_mask(32);"), "{str_}");
    // lldt (0f 00 /2) is privileged and fails loudly at its own address
    let lldt = decode_function("lldt", &[0x0f, 0x00, 0xd0, 0xc3], 0x7300, 0x7304).expect("lldt");
    assert!(matches!(
        instruction_support(&lldt.instructions[0]),
        translator::InstructionSupport::Implemented
    ));
    let lowered = emit_chunks(&[lldt], &EmitOptions::default())
        .expect("emit lldt")
        .remove(0)
        .c;
    assert!(
        lowered.contains("lx_unsupported(c,0x7300ull,4);"),
        "{lowered}"
    );
}

#[test]
fn privileged_interrupt_returns_fail_loud_instead_of_failing_the_build() {
    // 0xCF decodes to the 64-bit interrupt return; it must be built as a named runtime
    // trap so execution still fails loudly at its own address.
    let function = decode_function("iret", &[0xcf, 0xc3], 0x7200, 0x7202).expect("decode iret");
    assert!(matches!(
        instruction_support(&function.instructions[0]),
        translator::InstructionSupport::Implemented
    ));
    let iret = emit_chunks(&[function], &EmitOptions::default())
        .expect("emit iret")
        .remove(0)
        .c;
    assert!(iret.contains("lx_unsupported(c,0x7200ull,4);"), "{iret}");
}
