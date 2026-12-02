mod support;

use loader::analysis::{cfg, roots};
use loader::formats;
use loader::model::{DynamicInfo, ElfImage, PatchCounts, Relocation, Segment};

#[test]
fn reachable_cfg_and_patch_classes_have_exact_counts() {
    let code = [
        0xe8, 0x05, 0, 0, 0, // call 0x100a
        0x75, 0x03, // jne 0x100a
        0xff, 0xd0, // call rax
        0xc3, // ret
        0x64, 0x48, 0x8b, 0x00, // mov rax,fs:[rax]
        0x0f, 0x05, // syscall
        0x0f, 0xae, 0x38, // clflush [rax]
        0xc5, 0xf8, 0x77, // vzeroupper
        0xd9, 0xe8, // fld1
        0xc3, // ret
    ];
    let data = support::elf(0xfe10, &code, true);
    let image = formats::parse("analysis.elf", &data).expect("ELF");
    let seeds = roots::discover(&image, &data);
    assert!(seeds.contains(&0x1000));
    let result = cfg::analyze(&image, &data, &seeds).expect("analysis");
    assert_eq!(result.counts.functions, 2);
    assert_eq!(result.counts.instructions, 10);
    assert_eq!(result.counts.indirect_calls, 1);
    assert_eq!(result.patches.fs_memory, 1);
    assert_eq!(result.patches.raw_system, 1);
    assert_eq!(result.patches.cache_flush, 1);
    assert_eq!(result.patches.short_sites, 1);
    assert_eq!(result.patches.avx, 1);
    assert_eq!(result.patches.x87_mmx, 1);
}

#[test]
fn rip_relative_indirect_jump_yields_bounded_table_candidates() {
    let code = [0xff, 0x25, 0x7a, 0x12, 0, 0]; // jmp [rip+0x127a] -> 0x2280
    let mut data = support::elf(0xfe10, &code, true);
    support::put64(&mut data, 0x580, 0x1000);
    support::put64(&mut data, 0x588, 0);
    let image = formats::parse("table.elf", &data).expect("ELF");
    let result = cfg::analyze(&image, &data, &[0x1000]).expect("analysis");
    assert_eq!(result.counts.indirect_jumps, 1);
    assert_eq!(result.counts.jump_table_candidates, 1);
}

#[test]
fn unknown_executable_bytes_are_retained() {
    let data = support::elf(0xfe10, &[0xc3, 0xcc, 0xcc], false);
    let image = formats::parse("unknown.elf", &data).expect("ELF");
    let result = cfg::analyze(&image, &data, &[0x1000]).expect("analysis");
    assert_eq!(result.counts.instructions, 1);
    assert_eq!(result.counts.unknown_executable_bytes, 2);
}

#[test]
fn relinker_roots_do_not_promote_relocation_addressed_rx_data() {
    let image = ElfImage {
        file: "roots.elf".to_owned(),
        elf_type: 0xfe10,
        entry: 0x1000,
        segments: vec![Segment {
            kind: loader::constants::PT_LOAD,
            flags: loader::constants::PF_X,
            offset: 0,
            address: 0x1000,
            file_size: 0x20,
            memory_size: 0x20,
            alignment: 0x1000,
        }],
        dynamic: DynamicInfo {
            relocations: vec![Relocation {
                offset: 0x1000,
                symbol: u32::MAX,
                kind: 8,
                addend: Some(0x1010),
            }],
            ..DynamicInfo::default()
        },
        eh_frame_roots: Vec::new(),
        cies: Vec::new(),
        fdes: Vec::new(),
    };
    assert!(roots::discover(&image, &[0; 0x20]).contains(&0x1010));
    assert!(!roots::strong(&image).contains(&0x1010));
}

/// Nothing but the call that unloads a late module names its stop routine, so it is a root there.
/// The roots of every other module are as before.
#[test]
fn a_late_modules_stop_routine_is_a_root_and_no_others() {
    let data = support::elf(0xfe18, &[0xc3; 0x20], false);
    let mut image = formats::parse("stop.prx", &data).expect("ELF");
    let fini = loader::constants::DT_FINI;
    image.dynamic.entries = vec![(fini, 0x1010)];
    assert_eq!(roots::lifted(&image, false), roots::strong(&image));
    assert_eq!(roots::lifted(&image, false), [0x1000]);
    assert_eq!(roots::lifted(&image, true), [0x1000, 0x1010]);
    image.dynamic.entries = vec![(fini, 0x9000)];
    assert_eq!(roots::lifted(&image, true), [0x1000], "it is not in code");
}

#[test]
fn every_isa_patch_class_is_counted() {
    use iced_x86::{Decoder, DecoderOptions};
    let code = [
        0x66, 0x0f, 0x78, 0xc0, 1, 2, // extrq
        0xf2, 0x0f, 0x78, 0xc0, 1, 2, // insertq
        0x0f, 0x05, // syscall
        0x0f, 0x34, // sysenter
        0xcd, 0x80, // int 80h
        0x0f, 0xae, 0x38, // clflush [rax]
        0x0f, 0x01, 0xfa, // monitorx
        0x0f, 0x28, 0xc0, // movaps xmm0,xmm0
        0xc5, 0xf8, 0x77, // vzeroupper
        0x62, 0xf1, 0x7c, 0x48, 0x58, 0xc0, // vaddps zmm0,zmm0,zmm0
        0xd9, 0xe8, // fld1
    ];
    let mut decoder = Decoder::new(64, &code, DecoderOptions::NONE);
    let mut counts = PatchCounts::default();
    while decoder.can_decode() {
        let instruction = decoder.decode();
        assert!(!instruction.is_invalid(), "offset {}", instruction.ip());
        loader::analysis::patches::count(&instruction, &mut counts);
    }
    assert_eq!(counts.sse4a, 2);
    assert_eq!(counts.raw_system, 3);
    assert_eq!(counts.cache_flush, 1);
    assert_eq!(counts.amd_only, 1);
    assert_eq!(counts.scalar_sse, 3);
    assert_eq!(counts.avx, 1);
    assert_eq!(counts.avx512, 1);
    assert_eq!(counts.x87_mmx, 1);
}

#[test]
fn straight_line_red_zone_leaf_is_counted() {
    let code = [0x48, 0x8b, 0x44, 0x24, 0xf8, 0xc3];
    let data = support::elf(0xfe10, &code, false);
    let image = formats::parse("red-zone.elf", &data).expect("ELF");
    let result = cfg::analyze(&image, &data, &[0x1000]).expect("analysis");
    assert_eq!(result.patches.red_zone_leaves, 1);
}
