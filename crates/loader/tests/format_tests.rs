mod support;

use loader::formats;

#[test]
fn parses_ps4_and_ps5_sce_elf_types() {
    for elf_type in [0xfe00, 0xfe10, 0xfe18] {
        let data = support::elf(elf_type, &[0xc3], false);
        let image = formats::parse("fixture.elf", &data).expect("valid ELF");
        assert_eq!(image.elf_type, elf_type);
        assert_eq!(image.entry, 0x1000);
        assert_eq!(image.segments.len(), 1);
    }
}

#[test]
fn standard_dynamic_symbols_hash_and_relocations_are_parsed() {
    let data = support::elf(0xfe10, &[0xc3], true);
    let image = formats::parse("dynamic.elf", &data).expect("dynamic ELF");
    assert_eq!(image.dynamic.symbols.len(), 3);
    assert_eq!(image.dynamic.symbols[1].name, "nid#lib");
    assert_eq!(image.dynamic.symbols[1].section, 0);
    assert_eq!(image.dynamic.symbols[2].value, 0x1000);
    assert_eq!(image.dynamic.relocations.len(), 1);
    assert_eq!(image.dynamic.relocations[0].symbol, 1);
    assert_eq!(image.dynamic.relocations[0].addend, Some(0x1000));
}

#[test]
fn sce_relative_dynamic_tables_are_parsed() {
    let data = support::sce_elf();
    let image = formats::parse("sce.elf", &data).expect("SCE dynamic ELF");
    assert_eq!(image.dynamic.symbols.len(), 3);
    assert_eq!(image.dynamic.symbols[2].value, 0x1000);
    assert_eq!(image.dynamic.relocations.len(), 1);
    assert_eq!(image.dynamic.relocations[0].addend, Some(0x1000));
}

#[test]
fn eh_frame_header_contributes_fde_roots() {
    let data = support::eh_elf();
    let image = formats::parse("eh.elf", &data).expect("EH ELF");
    assert_eq!(image.eh_frame_roots, vec![0x1000]);
    assert_eq!(image.cies.len(), 1);
    assert_eq!(image.cies[0].augmentation, "zLR");
    assert_eq!(image.cies[0].data_alignment, -8);
    assert_eq!(image.fdes.len(), 1);
    assert_eq!(image.fdes[0].start, 0x1000);
    assert_eq!(image.fdes[0].size, 1);
    let lsda = image.fdes[0].lsda.as_ref().expect("LSDA");
    assert_eq!(lsda.call_sites[0].start, 0x1000);
    assert_eq!(lsda.call_sites[0].landing_pad, Some(0x1008));
}

#[test]
fn malformed_lsda_and_named_pointer_forms_are_rejected() {
    let mut data = support::eh_elf();
    data[0x273] = 9;
    let error = formats::parse("bad-lsda.elf", &data).expect_err("truncated call sites");
    assert_eq!(error.field, "LSDA call-site table");

    let mut encoding = support::eh_elf();
    encoding[0x232] = 0x5b;
    let error = formats::parse("bad-encoding.elf", &encoding).expect_err("unsupported form");
    assert!(error.reason.contains("unsupported DW_EH_PE application"));
}

#[test]
fn malformed_headers_and_ranges_are_rejected_with_context() {
    let mut data = support::elf(0xfe10, &[0xc3], false);
    support::put64(&mut data, 0x40 + 8, u64::MAX - 1);
    let error = formats::parse("bad.elf", &data).expect_err("range must fail");
    assert_eq!(error.file, "bad.elf");
    assert!(error.field.contains("segment"));

    let mut wrong_machine = support::elf(0xfe10, &[0xc3], false);
    support::put16(&mut wrong_machine, 0x12, 3);
    assert!(formats::parse("machine.elf", &wrong_machine).is_err());
}

#[test]
fn incomplete_dynamic_metadata_is_rejected() {
    let mut data = support::elf(0xfe10, &[0xc3], true);
    support::put64(&mut data, 0x300 + 8, 0);
    let error = formats::parse("dynamic.elf", &data).expect_err("bad string table");
    assert!(error.field.contains("string") || error.field.contains("dynamic"));
}
