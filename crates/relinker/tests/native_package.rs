use loader::constants::{ET_SCE_DYNAMIC, ET_SCE_EXEC, PF_X, PT_LOAD, SHN_UNDEF};
use loader::model::{
    DynamicInfo, ElfImage, Generation, Relocation, SceIdentifier, Segment, Symbol,
};
use relinker::{CodeExtent, ImportResolution, ModuleInput, RelinkInput};
fn module(path: &str, main: bool, code: Vec<u8>, symbols: Vec<Symbol>) -> ModuleInput {
    let address = if main { 0x40_0000 } else { 0 };
    let extents = instruction_extents(address, &code);
    ModuleInput {
        path: path.to_owned(),
        main,
        bytes: code.clone(),
        image: ElfImage {
            file: path.to_owned(),
            elf_type: if main { ET_SCE_EXEC } else { ET_SCE_DYNAMIC },
            entry: address,
            segments: vec![Segment {
                kind: PT_LOAD,
                flags: PF_X,
                offset: 0,
                address,
                file_size: code.len() as u64,
                memory_size: code.len() as u64,
                alignment: 0x1000,
            }],
            dynamic: dynamic(symbols),
            eh_frame_roots: Vec::new(),
            cies: Vec::new(),
            fdes: Vec::new(),
        },
        code_extents: extents,
        protected_targets: vec![address],
    }
}
fn dynamic(symbols: Vec<Symbol>) -> DynamicInfo {
    let identifier = SceIdentifier {
        id: "B".to_owned(),
        name: "libTest".to_owned(),
    };
    let module = SceIdentifier {
        id: "C".to_owned(),
        name: "test.prx".to_owned(),
    };
    let imported = symbols.iter().any(|symbol| symbol.section == SHN_UNDEF);
    DynamicInfo {
        symbols,
        import_libraries: imported.then(|| identifier.clone()).into_iter().collect(),
        export_libraries: (!imported).then_some(identifier).into_iter().collect(),
        import_modules: imported.then(|| module.clone()).into_iter().collect(),
        export_modules: (!imported).then_some(module).into_iter().collect(),
        ..DynamicInfo::default()
    }
}
fn instruction_extents(base: u64, code: &[u8]) -> Vec<CodeExtent> {
    use iced_x86::{Decoder, DecoderOptions};
    let mut decoder = Decoder::with_ip(64, code, base, DecoderOptions::NONE);
    let mut extents = Vec::new();
    while decoder.can_decode() {
        let instruction = decoder.decode();
        assert!(!instruction.is_invalid());
        extents.push(CodeExtent {
            address: instruction.ip(),
            size: instruction.len(),
        });
    }
    extents
}
fn fixture() -> RelinkInput {
    #[rustfmt::skip]
    let code = vec![
        0xE8, 0, 0, 0, 0,                         // direct call
        0xFF, 0xD0,                               // indirect call rax
        0x64, 0x48, 0x8B, 0x04, 0x25, 0x28, 0, 0, 0, // fs load
        0x0F, 0xAE, 0x38,                         // clflush [rax]
        0xC3,
    ];
    let import = Symbol {
        binding: 1,
        name: "NID_TEST#B#C".to_owned(),
        value: 0,
        size: 0,
        kind: 2,
        section: SHN_UNDEF,
    };
    let export = Symbol {
        binding: 1,
        name: "NID_TEST#B#C".to_owned(),
        value: 0,
        size: 1,
        kind: 2,
        section: 1,
    };
    let mut input = RelinkInput {
        generation: Generation::Ps4,
        title: "Synthetic Native".to_owned(),
        title_id: "TEST00001".to_owned(),
        modules: vec![
            module("eboot.bin", true, code, vec![import]),
            module("sce_module/test.prx", false, vec![0xC3], vec![export]),
        ],
    };
    input.modules[0].image.dynamic.relocations.push(Relocation {
        offset: 0x40_0000,
        symbol: 0,
        kind: 7,
        addend: Some(0),
    });
    input
}
#[test]
fn conversion_is_deterministic_and_records_bundled_nids() {
    let first = relinker::build(&fixture()).expect("first build");
    let second = relinker::build(&fixture()).expect("second build");
    assert_eq!(first.files.len(), second.files.len());
    for (left, right) in first.files.iter().zip(second.files.iter()) {
        assert_eq!(left.name, right.name);
        assert_eq!(left.bytes, right.bytes);
    }
    assert!(first.manifest.imports.iter().any(|import| {
        import.nid == "NID_TEST"
            && import.library == "libTest"
            && import.slot == 0x40_0000
            && import.resolution == ImportResolution::BundledGuest
    }));
    assert!(
        first
            .manifest
            .patches
            .iter()
            .any(|patch| patch.class == "fs-memory")
    );
    assert!(
        first
            .manifest
            .patches
            .iter()
            .any(|patch| patch.class == "cache-flush" && patch.replacement == "909090")
    );
}
#[test]
fn thunk_segment_does_not_overlap_rw_data() {
    let mut input = fixture();
    let main = &mut input.modules[0];
    main.bytes.resize(0x108, 0);
    main.bytes[0x100..0x108].copy_from_slice(&0x4800_0000u64.to_le_bytes());
    main.image.segments[0].memory_size = 0x3000;
    main.image.segments.push(Segment {
        kind: PT_LOAD,
        flags: 6,
        offset: 0x100,
        address: 0x401000,
        file_size: 8,
        memory_size: 0x1000,
        alignment: 0x1000,
    });
    let package = relinker::build(&input).expect("overlapping load package");
    let segments = &package.manifest.modules[0].segments;
    let thunk = segments.last().expect("thunk segment");
    assert_eq!(segments.len(), 3);
    assert_eq!(thunk.flags, 5);
    assert!(thunk.address >= 0x403000);
}
#[test]
fn imports_are_library_qualified_and_preserve_unknown_ids() {
    let mut different = fixture();
    different.modules[0].image.dynamic.import_libraries[0].name = "libOther".to_owned();
    let package = relinker::build(&different).expect("different library");
    assert_eq!(package.manifest.imports.len(), 1);
    assert_eq!(package.manifest.imports[0].library, "libOther");
    assert_eq!(package.manifest.imports[0].slot, 0x40_0000);
    assert_eq!(
        package.manifest.imports[0].resolution,
        ImportResolution::Missing
    );

    let mut unknown = fixture();
    unknown.modules[0].image.dynamic.import_libraries.clear();
    let package = relinker::build(&unknown).expect("unknown ID retained");
    assert_eq!(package.manifest.imports[0].library, "unknown-library-id:B");

    let mut malformed = fixture();
    malformed.modules[0].image.dynamic.symbols[0].name = "NID_TEST#B".to_owned();
    let error = relinker::build(&malformed).expect_err("malformed symbol");
    assert!(
        error
            .to_string()
            .contains("malformed symbol identity 'NID_TEST#B'")
    );
}
#[test]
fn pe_has_fixed_base_sections_exception_directory_and_checksum() {
    let package = relinker::build(&fixture()).expect("build");
    let pe = &package.files[0].bytes;
    assert_eq!(&pe[..2], b"MZ");
    assert_eq!(&pe[0x80..0x84], b"PE\0\0");
    assert_eq!(u16::from_le_bytes(pe[0x86..0x88].try_into().unwrap()), 3);
    assert_eq!(
        u64::from_le_bytes(pe[0xb0..0xb8].try_into().unwrap()),
        0x40_0000
    );
    assert_eq!(
        u32::from_le_bytes(pe[0xa8..0xac].try_into().unwrap()),
        0x1000
    );
    assert_ne!(u32::from_le_bytes(pe[0xd8..0xdc].try_into().unwrap()), 0);
    assert_eq!(
        u32::from_le_bytes(pe[0x120..0x124].try_into().unwrap()),
        0x2000
    );
}
#[cfg(windows)]
#[test]
fn synthetic_pe_starts_and_exits_zero_on_windows() {
    use std::process::Command;
    let package = relinker::build_trace_fixture(&fixture()).expect("converted trace fixture");
    let pe = &package
        .files
        .iter()
        .find(|file| file.name == "app.exe")
        .expect("fixture PE")
        .bytes;
    let retained = std::env::var_os("PSXRS_FIXTURE_PE").map(std::path::PathBuf::from);
    let path = retained.clone().unwrap_or_else(|| {
        std::env::temp_dir().join(format!("psxrs-native-{}.exe", std::process::id()))
    });
    std::fs::write(&path, pe).expect("write PE");
    let output = Command::new(&path).output().expect("start PE");
    assert!(output.status.success(), "status: {:?}", output.status);
    assert_eq!(output.stdout, relinker::constants::TRACE_TEXT);
    if let Some(inspector) = std::env::var_os("PSXRS_LLVM_READOBJ") {
        let inspected = Command::new(inspector)
            .args(["--file-headers", "--sections", "--coff-imports", "--unwind"])
            .arg(&path)
            .output()
            .expect("inspect PE");
        assert!(inspected.status.success());
        let text = String::from_utf8(inspected.stdout).expect("llvm output");
        for expected in [
            "IMAGE_FILE_MACHINE_AMD64",
            ".text",
            "WriteFile",
            "RuntimeFunction",
        ] {
            assert!(text.contains(expected), "missing {expected}: {text}");
        }
    }
    if retained.is_none() {
        let _ = std::fs::remove_file(path);
    }
}
