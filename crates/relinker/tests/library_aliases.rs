#![allow(clippy::expect_used)]

use loader::constants::{ET_SCE_DYNAMIC, ET_SCE_EXEC, PF_X, PT_LOAD, SHN_UNDEF};
use loader::model::{
    DynamicInfo, ElfImage, Generation, Relocation, SceIdentifier, Segment, Symbol,
};
use relinker::{CodeExtent, ImportResolution, ModuleInput, RelinkInput};

/// A module whose one symbol is `NID_TEST` from library id `B`, named `library`.
fn module(path: &str, main: bool, library: &str, imported: bool) -> ModuleInput {
    let address = if main { 0x40_0000 } else { 0 };
    let code = vec![0xC3; 0x10];
    let identifier = SceIdentifier {
        id: "B".to_owned(),
        name: library.to_owned(),
    };
    let module = SceIdentifier {
        id: "C".to_owned(),
        name: "test.prx".to_owned(),
    };
    let symbol = Symbol {
        binding: 1,
        name: "NID_TEST#B#C".to_owned(),
        value: 0,
        size: u64::from(!imported),
        kind: 2,
        section: if imported { SHN_UNDEF } else { 1 },
    };
    let mut dynamic = DynamicInfo {
        symbols: vec![symbol],
        ..DynamicInfo::default()
    };
    if imported {
        dynamic.import_libraries.push(identifier);
        dynamic.import_modules.push(module);
        dynamic.relocations.push(Relocation {
            offset: address + 8,
            symbol: 0,
            kind: 7,
            addend: Some(0),
        });
    } else {
        dynamic.export_libraries.push(identifier);
        dynamic.export_modules.push(module);
    }
    ModuleInput {
        path: path.to_owned(),
        main,
        late: false,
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
            dynamic,
            eh_frame_roots: Vec::new(),
            cies: Vec::new(),
            fdes: Vec::new(),
        },
        code_extents: (0..code.len() as u64)
            .map(|offset| CodeExtent {
                address: address + offset,
                size: 1,
            })
            .collect(),
        protected_targets: vec![address],
    }
}

fn input(imported_library: &str) -> RelinkInput {
    RelinkInput {
        generation: Generation::Ps4,
        title: "Synthetic Aliases".to_owned(),
        title_id: "TEST00004".to_owned(),
        modules: vec![
            module("eboot.bin", true, imported_library, true),
            module("sce_module/libc.prx", false, "libc", false),
        ],
    }
}

/// A `libSceLibcInternal` import binds to the bundled libc's export of the same NID, and the
/// manifest export it names is the one `provides` selects.
#[test]
fn libc_internal_imports_bind_to_the_bundled_libc() {
    let package = relinker::build(&input("libSceLibcInternal")).expect("build");
    let import = &package.manifest.imports[0];
    assert_eq!(import.library, "libSceLibcInternal");
    assert_eq!(import.resolution, ImportResolution::BundledGuest);
    assert_eq!(import.provider.as_deref(), Some("sce_module/libc.prx"));
    let exports: Vec<_> = package
        .manifest
        .exports
        .iter()
        .filter(|export| export.provides(import))
        .collect();
    assert_eq!(exports.len(), 1);
    assert_eq!(exports[0].library, "libc");
}

/// A library with no alias stays missing even when another library exports the NID.
#[test]
fn other_libraries_are_not_aliased() {
    let package = relinker::build(&input("libSceOther")).expect("build");
    let import = &package.manifest.imports[0];
    assert_eq!(import.resolution, ImportResolution::Missing);
    assert!(
        package
            .manifest
            .exports
            .iter()
            .all(|export| !export.provides(import))
    );
}
