use std::collections::BTreeSet;

use translator::{
    EmitOptions, decode_function, decode_function_in_image, emit_chunks, emit_function_table,
    recognize_jump_tables, resume_owners,
};

#[test]
fn decode_enforces_exact_boundaries_and_invalid_bytes() {
    let function = decode_function("ok", &[0x48, 0x01, 0xd8, 0xc3], 0x1000, 0x1004).unwrap();
    assert_eq!(function.instructions.len(), 2);
    let mismatch = decode_function("bad", &[0x90], 0x1000, 0x1002).unwrap_err();
    assert!(mismatch.to_string().contains("boundary"));
    let truncated = decode_function("bad", &[0x48], 0x1000, 0x1001).unwrap_err();
    assert_eq!(truncated.address, 0x1000);
    assert_eq!(truncated.field, "opcode");
}

#[test]
fn generated_c_uses_locals_width_rules_and_lazy_flags() {
    // mov eax, -1; mov ah, 0x12; add ax, 1; cmp eax, 0; setne cl; ret
    let bytes = [
        0xb8, 0xff, 0xff, 0xff, 0xff, 0xb4, 0x12, 0x66, 0x83, 0xc0, 0x01, 0x83, 0xf8, 0, 0x0f,
        0x95, 0xc1, 0xc3,
    ];
    let function = decode_function("widths", &bytes, 0x2000, 0x2012).unwrap();
    let c = &emit_chunks(&[function], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("r0=c->gpr[0]"), "{c}");
    assert!(c.contains("r0=(0xffffffffull)&lx_mask(32)"), "{c}");
    assert!(c.contains("lx_mask(8)<<8"), "{c}");
    // cmp redefines every flag add sets, so add records nothing (`flag_live.rs`).
    assert!(c.contains("lx_flags_none(&F,LX_ADD,16"), "{c}");
    assert!(c.contains("lx_cond(&F,LX_NE)"), "{c}");
}

#[test]
fn repeat_strings_use_count_and_only_compares_consult_zf() {
    let movs = decode_function("movs", &[0xf3, 0x48, 0xa5, 0xc3], 0x2100, 0x2104).unwrap();
    let movs = &emit_chunks(&[movs], &EmitOptions::default()).unwrap()[0].c;
    assert!(movs.contains("while(n){n--;"), "{movs}");
    assert!(movs.contains("r1=n;"), "{movs}");
    assert!(!movs.contains("LX_ZF))break"), "{movs}");

    let cmps = decode_function("cmps", &[0xf3, 0x48, 0xa7, 0xc3], 0x2200, 0x2204).unwrap();
    let cmps = &emit_chunks(&[cmps], &EmitOptions::default()).unwrap()[0].c;
    assert!(
        cmps.contains("if(!(lx_materialize(&F)&LX_ZF))break;"),
        "{cmps}"
    );
}

#[test]
fn jump_table_requires_a_bound_and_reads_exact_targets() {
    let mut image = vec![0u8; 0x120];
    // cmp eax,1; ja ret; jmp qword ptr [rax*8+0x1100]; ret; ret
    image[..13].copy_from_slice(&[
        0x83, 0xf8, 1, 0x77, 7, 0xff, 0x24, 0xc5, 0x00, 0x11, 0, 0, 0xc3,
    ]);
    image[13] = 0xc3;
    image[0x100..0x108].copy_from_slice(&0x100cu64.to_le_bytes());
    image[0x108..0x110].copy_from_slice(&0x100du64.to_le_bytes());
    let function = decode_function_in_image("table", &image, 0x1000, 0x1000, 0x100e).unwrap();
    let tables = recognize_jump_tables(&function);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].targets, vec![0x100c, 0x100d]);
}

#[test]
fn simd_is_lowered_and_dispatch_still_fails_at_exact_address() {
    let simd = decode_function("simd", &[0x0f, 0x58, 0xc1], 0x3000, 0x3003).unwrap();
    let c = &emit_chunks(&[simd], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("LX_PS(add,LX_VADD,c,0,0,0,1,0,0)"), "{c}");

    let one = decode_function("one", &[0xc3], 0x3001, 0x3002).unwrap();
    let table = emit_function_table(&[one]);
    assert!(table.contains("case 0x3001ull"));
    assert!(table.contains("lx_unsupported(c,c->rip,6)"));
}

#[test]
fn vex_width_and_upper_lane_rules_are_explicit() {
    let ymm = decode_function("ymm", &[0xc5, 0xf4, 0x58, 0xc2], 0x6000, 0x6004).unwrap();
    let c = &emit_chunks(&[ymm], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("lx_add_ps256(c,0,1,0,2,0,0)"), "{c}");

    let xmm = decode_function("xmm", &[0xc5, 0xf0, 0x58, 0xc2], 0x6010, 0x6014).unwrap();
    let c = &emit_chunks(&[xmm], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("LX_PS(add,LX_VADD,c,0,1,0,2,0,1)"), "{c}");
}

#[test]
fn portable_header_has_wasm_aliasing_and_mxcsr_paths() {
    let header = translator::runtime_header();
    assert!(header.contains("defined(__wasm_simd128__)"));
    assert!(header.contains("wasm_v128_load"));
    assert!(header.contains("wasm_f32x4_add"));
    assert!(header.contains("LX_DEFINE_BIN(add,ps"));
    assert!(header.contains("base<n;base+=16"));
    assert!(header.contains("for(int h=0;h<2;h++)"));
    assert!(header.contains("memcpy(v,c->ymm[r].bytes,n)"));
    assert!(header.contains("c->mxcsr&64"));
    assert!(header.contains("c->mxcsr&0x8000"));
}

#[test]
fn mmx_aliases_x87_and_emms_restores_empty_tags() {
    let function = decode_function("mmx", &[0x0f, 0xfc, 0xc1, 0x0f, 0x77], 0x6100, 0x6105).unwrap();
    let c = &emit_chunks(&[function], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("lx_vec_int(c,0,16,16,0,17,0,8,1,0)"), "{c}");
    assert!(c.contains("lx_emms(c)"), "{c}");
}

#[test]
fn rex_excludes_high_bytes_and_x87_constant_is_lowered() {
    // Without REX this is AH; with REX it is SPL. iced-x86 enforces the encoding restriction.
    let rex = decode_function("rex", &[0x40, 0xb4, 0x12], 0x4000, 0x4003).unwrap();
    let c = &emit_chunks(&[rex], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("r4=(r4&~(lx_mask(8)<<0))"), "{c}");
    assert!(!c.contains("lx_mask(8)<<8"), "{c}");

    let x87 = decode_function("x87", &[0xd9, 0xe8], 0x5000, 0x5002).unwrap();
    let c = &emit_chunks(&[x87], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("lx_x87_push(c,LX_X87_ONE)"), "{c}");
}

#[test]
fn only_the_listed_points_get_a_label_and_a_case() {
    let setjmp_caller = decode_function(
        "setjmp_caller",
        &[0xe8, 0xfb, 0x0f, 0, 0, 0x48, 0xff, 0xc0, 0xc3],
        0x1000,
        0x1009,
    )
    .unwrap();
    let lsda = decode_function("lsda", &[0x90, 0xc3], 0x3000, 0x3002).unwrap();
    let functions = vec![setjmp_caller, lsda];
    // A function's start needs no row, and 0x4000 is in no function.
    let points = BTreeSet::from([0x1005, 0x3000, 0x3001, 0x4000]);
    let owners = resume_owners(&functions, &points);
    assert_eq!(owners, [(0x1005, 0x1000), (0x3001, 0x3000)]);
    let options = EmitOptions {
        resume_points: points,
        ..EmitOptions::default()
    };
    let c = &emit_chunks(&functions, &options).unwrap()[0].c;
    for point in ["1005", "3001"] {
        assert!(
            c.contains(&format!("case 0x{point}ull:goto L_{point};")),
            "{c}"
        );
    }
    for point in ["1000", "1008"] {
        assert!(!c.contains(&format!("L_{point}")), "{c}");
    }
    let plain = &emit_chunks(&functions, &EmitOptions::default()).unwrap()[0].c;
    assert!(!plain.contains("resume_pc"), "{plain}");
    // State is published by the call itself (to the callee's RIP), not after every instruction.
    // Under the ABI a call publishes no status flag (`flag_live.rs`).
    assert!(c.contains("c->rflags=F.old|2;c->rip=0x2000ull"));
    assert!(!c.contains("c->rflags=F.old|2;c->rip=0x1005ull"), "{c}");
    // The call must come back to its return address, with rsp just above the slot it was in.
    assert!(c.contains("(c->rip!=0x1005ull)|(c->gpr[4]!=r4+8)"), "{c}");
    assert!(c.contains("lx_return(c,r4,0x1005ull,0x1000ull))return;"));
    assert!(c.contains("default:lx_unsupported(c,p,7)"));
}

#[test]
fn indirect_calls_push_guest_return_addresses_before_dispatch() {
    let function = decode_function("indirect", &[0xff, 0xd0, 0xc3], 0x7000, 0x7003).unwrap();
    let c = &emit_chunks(&[function], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("lx_store(c,r4,8,0x7002ull)"), "{c}");
    assert!(c.contains("c->rip=t;lx_dispatch(c)"), "{c}");
}

#[test]
fn sparse_instruction_extents_keep_addresses_and_module_bias() {
    let function = translator::decode_instruction_extents(
        "sparse",
        0x1000,
        &[(0x1000, vec![0x90]), (0x1010, vec![0xc3])],
        0x1_0000,
    )
    .unwrap();
    assert_eq!(function.start, 0x1_1000);
    assert_eq!(function.end, 0x1_1011);
    assert_eq!(function.instructions[0].ip(), 0x1_1000);
    assert_eq!(function.instructions[1].ip(), 0x1_1010);
}

#[test]
fn instruction_trace_is_emitted_only_for_selected_functions() {
    let traced = decode_function("traced", &[0x90, 0xc3], 0x1000, 0x1002).unwrap();
    let plain = decode_function("plain", &[0x90, 0xc3], 0x2000, 0x2002).unwrap();
    let options = EmitOptions {
        traced_functions: BTreeSet::from([0x1000]),
        ..EmitOptions::default()
    };

    let c = &emit_chunks(&[traced, plain], &options).unwrap()[0].c;
    assert_eq!(c.matches("lx_trace_instruction").count(), 2);
    assert!(c.contains("lx_trace_instruction(c,0x1000ull"));
    assert!(!c.contains("lx_trace_instruction(c,0x2000ull"));
}

#[test]
fn g7_integer_simd_and_string_families_are_covered() {
    let cases: &[&[u8]] = &[
        &[0x90],
        &[0xf3, 0xa5],
        &[0xc4, 0xe2, 0xe0, 0xf2, 0xc1],
        &[0xc4, 0xe2, 0xe8, 0xf7, 0xc1],
        &[0xc4, 0xe3, 0x75, 0x40, 0xc2, 0xff],
    ];
    for (index, bytes) in cases.iter().enumerate() {
        let function = decode_function(
            format!("g7-{index}"),
            bytes,
            0x8000,
            0x8000 + bytes.len() as u64,
        )
        .unwrap();
        assert_eq!(function.instructions.len(), 1);
        assert_eq!(
            translator::instruction_support(&function.instructions[0]),
            translator::InstructionSupport::Implemented
        );
    }
}
