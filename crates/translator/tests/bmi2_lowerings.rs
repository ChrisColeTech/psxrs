#![allow(clippy::expect_used)]

//! BMI2, ADX, the cache instructions and the x87 forms the first PS5 build refused (26 records,
//! 34,727 sites in GTA VI) are lowered. The default run checks the emitted code;
//! `executed_bmi2.rs` runs the same forms against the host CPU.

use translator::{EmitOptions, decode_function, emit_chunks};

fn emitted(bytes: &[u8]) -> String {
    let mut code = bytes.to_vec();
    code.push(0xc3);
    let function = decode_function("bmi2", &code, 0x7000, 0x7000 + code.len() as u64)
        .expect("decode instruction");
    // The lowering as written: flag liveness (`flag_live.rs`) drops records the `ret` never reads.
    emit_chunks(&[function], &EmitOptions::default())
        .expect("emit instruction")
        .remove(0)
        .c
        .replace("lx_flags_none(&F,", "lx_flags(&F,")
        .replace("lx_flags_new(&F,", "lx_flags(&F,")
}

#[test]
fn every_form_is_lowered_without_a_trap() {
    #[rustfmt::skip]
    let forms: &[(&[u8], &[&str])] = &[
        // mulx r8,r9,rbx: rdx times rbx, low half written before the high half
        (&[0xc4, 0x62, 0xb3, 0xf6, 0xc3],
         &["(__uint128_t)(r2&lx_mask(64))*", "r9=(lo)&lx_mask(64);r8=(hi)&lx_mask(64);"]),
        // rorx r8,rax,13
        (&[0xc4, 0x63, 0xfb, 0xf0, 0xc0, 0x0d], &["q=(v>>13)|(v<<51);"]),
        // rorx r8d,eax,31 (32-bit: the complement count is 1)
        (&[0xc4, 0x63, 0x7b, 0xf0, 0xc0, 0x1f], &["q=(v>>31)|(v<<1);", "r8=(q)&lx_mask(32);"]),
        // shlx r8,rax,rcx / shrx / sarx: the count masked to the width, no flags
        (&[0xc4, 0x62, 0xf1, 0xf7, 0xc0], &["&63);uint64_t q=v<<n;"]),
        (&[0xc4, 0x62, 0xf3, 0xf7, 0xc0], &["&63);uint64_t q=v>>n;"]),
        (&[0xc4, 0x62, 0xf2, 0xf7, 0xc0], &["q=(uint64_t)((int64_t)lx_sx(v,64)>>n);"]),
        // shlx r8d,eax,ecx
        (&[0xc4, 0x62, 0x71, 0xf7, 0xc0], &["&31);uint64_t q=v<<n;"]),
        // bzhi r8,rax,rcx: CF when the index is past the width
        (&[0xc4, 0x62, 0xf0, 0xf5, 0xc0],
         &["r=n<64?v&lx_mask(n):v;", "q=n>63?LX_CF:0;lx_flags(&F,LX_BIT,64,v,q,r,2241);"]),
        // pext r8,rax,rbx / pdep r8,rax,rbx
        (&[0xc4, 0x62, 0xfa, 0xf5, 0xc3], &["if(v&(m&-m))q|=k;k<<=1;"]),
        (&[0xc4, 0x62, 0xfb, 0xf5, 0xc3], &["if(v&k)q|=m&-m;k<<=1;"]),
        // adcx r11,rbx / adox r11,rax: one flag in, the same flag out
        (&[0x66, 0x4c, 0x0f, 0x38, 0xf6, 0xdb],
         &["+((f&LX_CF)?1:0);", "F.old=(f&~(uint64_t)LX_CF)|((s>>64)?LX_CF:0);F.defined=0;"]),
        (&[0xf3, 0x4c, 0x0f, 0x38, 0xf6, 0xd8],
         &["+((f&LX_OF)?1:0);", "F.old=(f&~(uint64_t)LX_OF)|((s>>64)?LX_OF:0);F.defined=0;"]),
        // clzero: the 64-byte line holding rax
        (&[0x0f, 0x01, 0xfc], &["uint64_t a=r0&~63ull;for(int k=0;k<64;k+=8)lx_store(c,a+k,8,0);"]),
        // mwaitx ends its wait at once
        (&[0x0f, 0x01, 0xfb], &["lx_pause();"]),
        // ficomp word ptr [rsi+0x28]; ffree st(0)
        (&[0xde, 0x5e, 0x28], &["lx_x87_compare(c,lx_x87_get(c,0),lx_x87_load(c,", ",2,1),0,1);"]),
        (&[0xdd, 0xc0], &["lx_x87_tag(c,lx_x87_slot(c,0),3);"]),
    ];
    for (bytes, expected) in forms {
        let c = emitted(bytes);
        for text in *expected {
            assert!(c.contains(text), "{bytes:02x?}: expected {text} in\n{c}");
        }
        assert!(
            !c.contains("lx_unsupported(c,0x7000ull"),
            "{bytes:02x?}\n{c}"
        );
    }
}

/// Hints and flushes emit nothing; `lar` is a named run-time trap, not a build refusal.
#[test]
fn hints_are_empty_and_lar_traps_when_reached() {
    #[rustfmt::skip]
    let hints: &[&[u8]] = &[
        &[0x0f, 0x0d, 0x0e],       // prefetchw [rsi]
        &[0x0f, 0x18, 0x16],       // prefetcht1 [rsi]
        &[0x0f, 0xae, 0x3e],       // clflush [rsi]
        &[0x66, 0x0f, 0xae, 0x36], // clwb [rsi]
        &[0x0f, 0x01, 0xfa],       // monitorx
    ];
    for bytes in hints {
        let c = emitted(bytes);
        assert!(
            !c.contains("lx_unsupported(c,0x7000ull"),
            "{bytes:02x?}\n{c}"
        );
        // Nothing but the test's own `ret` (one load of the return address) touches memory.
        assert!(!c.contains("lx_store("), "{c}");
        assert_eq!(c.matches("lx_load(").count(), 1, "{c}");
    }
    // lar eax,cx
    let c = emitted(&[0x0f, 0x02, 0xc1]);
    assert!(c.contains("lx_unsupported(c,0x7000ull,4);return;"), "{c}");
    let support = |bytes: &[u8]| {
        let mut decoder =
            iced_x86::Decoder::with_ip(64, bytes, 0x7000, iced_x86::DecoderOptions::NONE);
        translator::instruction_support(&decoder.decode())
    };
    assert!(matches!(
        support(&[0x0f, 0x02, 0xc1]),
        translator::InstructionSupport::Implemented
    ));
}
