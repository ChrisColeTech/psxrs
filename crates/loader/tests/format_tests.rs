mod support;

use loader::formats;
use loader::model::{DynamicInfo, SceIdentifier, Symbol};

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
    assert_eq!(image.dynamic.symbols[1].name, "NID#B#C");
    assert_eq!(image.dynamic.symbols[1].section, 0);
    assert_eq!(image.dynamic.symbols[2].value, 0x1000);
    assert_eq!(image.dynamic.relocations.len(), 1);
    assert_eq!(image.dynamic.relocations[0].symbol, 1);
    assert_eq!(image.dynamic.relocations[0].addend, Some(0x1000));
    assert_eq!(image.dynamic.import_libraries[0].id, "B");
    assert_eq!(image.dynamic.import_libraries[0].name, "libKernel");
    assert_eq!(image.dynamic.import_modules[0].id, "C");
    assert_eq!(image.dynamic.import_modules[0].name, "libkernel");
    let identity = image
        .dynamic
        .symbol_identity(&image.dynamic.symbols[1])
        .expect("symbol identity");
    assert_eq!(identity.library, "libKernel");
    assert_eq!(identity.module, "libkernel");
    let imports = image.dynamic.imports("eboot.bin").expect("imports");
    assert_eq!(imports[0].requester, "eboot.bin");
    assert_eq!(imports[0].slot, 0x1000);
    assert_eq!(imports[0].library, "libKernel");
    assert_eq!(imports[0].nid, "NID");
    assert_eq!(imports[0].addend, 0x1000);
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

/// A stored LSDA pointer of 0 says that the function has none, though the pointer's encoding is
/// relative to its own field. What follows the field is not an LSDA.
#[test]
fn a_stored_lsda_pointer_of_zero_is_no_lsda() {
    let mut data = support::eh_elf();
    support::put32(&mut data, 0x244, 0);
    let image = formats::parse("no-lsda.elf", &data).expect("EH ELF");
    assert_eq!(image.fdes.len(), 1);
    assert_eq!(image.fdes[0].lsda_address, None);
    assert!(image.fdes[0].lsda.is_none());
}

/// The record of a function the linker removed: its start, relative to its own field, is 0. The
/// header's one row no longer matches it, so the header is not used, and the 0 decides.
#[test]
fn the_record_of_a_removed_function_is_dropped_where_records_are_read() {
    let mut data = support::eh_elf();
    let signs = formats::fde_signs("eh.elf", &data).expect("signs");
    assert_eq!((signs.records, signs.header_usable), (1, true));
    assert_eq!((signs.zero_and_unlisted, signs.removed_lsdas), (0, 0));
    support::put32(&mut data, 0x23b, 0);
    let image = formats::parse("removed.elf", &data).expect("EH ELF");
    assert!(image.fdes.is_empty());
    let signs = formats::fde_signs("removed.elf", &data).expect("signs");
    assert_eq!((signs.records, signs.header_usable), (1, false));
    assert_eq!((signs.zero_and_unlisted, signs.removed_lsdas), (1, 1));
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

#[test]
fn symbol_identity_preserves_unknown_ids_and_names_malformed_shapes() {
    let dynamic = DynamicInfo {
        import_libraries: vec![SceIdentifier {
            id: "B".to_owned(),
            name: "libKernel".to_owned(),
        }],
        ..DynamicInfo::default()
    };
    let symbol = Symbol {
        binding: 1,
        name: "NID#B#Z".to_owned(),
        value: 0,
        size: 0,
        kind: 2,
        section: 0,
    };
    let identity = dynamic.symbol_identity(&symbol).expect("identity");
    assert_eq!(identity.library, "libKernel");
    assert_eq!(identity.module, "unknown-module-id:Z");

    let malformed = Symbol {
        binding: 1,
        name: "NID#B".to_owned(),
        ..symbol
    };
    let error = dynamic
        .symbol_identity(&malformed)
        .expect_err("malformed identity");
    assert!(error.contains("malformed symbol identity 'NID#B'"));
}
