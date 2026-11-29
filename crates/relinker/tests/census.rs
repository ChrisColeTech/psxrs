use psxrs_relinker::{PatchAction, PatchClass, RedZoneError, plan_patches, plan_red_zone};

#[test]
fn synthetic_stream_covers_every_r0_patch_class() {
    #[rustfmt::skip]
    let code = [
        0x64, 0x8B, 0x00,                               // mov eax, fs:[rax]
        0x64, 0x48, 0x8B, 0x04, 0x25, 0x28, 0, 0, 0,    // mov rax, fs:[28h]
        0x66, 0x0F, 0x78, 0xC1, 0x08, 0x04,             // extrq xmm1, 8, 4
        0xF2, 0x0F, 0x79, 0xC1,                         // insertq xmm0, xmm1
        0x0F, 0x05,                                     // syscall
        0xCD, 0x80,                                     // int 80h
        0x0F, 0xAE, 0x3F,                               // clflush [rdi]
        0x66, 0x0F, 0xAE, 0x3F,                         // clflushopt [rdi]
        0x66, 0x0F, 0xAE, 0x37,                         // clwb [rdi]
        0x0F, 0x01, 0xFA,                               // monitorx
        0x0F, 0x01, 0xFB,                               // mwaitx
        0x0F, 0x01, 0xFC,                               // clzero
        0x0F, 0x01, 0xFD,                               // rdpru
    ];
    let records = plan_patches(0x1000, &code).expect("fixture decodes");
    for class in [
        PatchClass::FsMemory,
        PatchClass::Sse4aBitfield,
        PatchClass::RawSystem,
        PatchClass::CacheFlush,
        PatchClass::AmdOnly,
    ] {
        assert!(
            records.iter().any(|record| record.class == class),
            "missing {}",
            class.name()
        );
    }
    assert!(records.iter().all(|record| {
        record.original == code[record.offset..record.offset + record.original.len()]
    }));
    assert_eq!(records[0].action, PatchAction::BlockCopyRequired);
    assert_eq!(records[1].action, PatchAction::DirectJump);
    let short_sse = records
        .iter()
        .find(|record| record.instruction == "insertq")
        .expect("insertq record");
    assert_eq!(short_sse.action, PatchAction::BlockCopyRequired);
}

#[test]
fn invalid_stream_reports_its_offset() {
    let error = plan_patches(0x2000, &[0x90, 0x0F]).expect_err("truncated escape is invalid");
    assert_eq!(error.offset, 1);
}

#[test]
fn red_zone_plan_lowers_rsp_and_moves_negative_slots() {
    #[rustfmt::skip]
    let leaf = [
        0x48, 0x89, 0x7C, 0x24, 0xE0, // mov [rsp-20h], rdi
        0x48, 0x8B, 0x44, 0x24, 0xF8, // mov rax, [rsp-8]
        0xC3,                         // ret
    ];
    let plan = plan_red_zone(0x3000, &leaf).expect("straight-line leaf is supported");
    assert_eq!(plan.stack_lowering, 128);
    assert_eq!(plan.raises_before_return, 1);
    assert_eq!(plan.adjustments[0].original_displacement, -32);
    assert_eq!(plan.adjustments[0].adjusted_displacement, 96);
    assert_eq!(plan.adjustments[1].adjusted_displacement, 120);
}

#[test]
fn red_zone_planner_refuses_calls_and_non_red_zone_functions() {
    assert_eq!(
        plan_red_zone(0, &[0xE8, 0, 0, 0, 0, 0xC3]),
        Err(RedZoneError::UnsupportedControlFlow)
    );
    assert_eq!(
        plan_red_zone(0, &[0x48, 0x8B, 0x44, 0x24, 0x08, 0xC3]),
        Err(RedZoneError::NoRedZoneUse)
    );
}
