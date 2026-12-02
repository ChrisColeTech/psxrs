//! Late modules in the build: placed after all others, left out of the start, and imported from
//! through slots that are not bound yet. A title without any is built as before.
#![allow(clippy::expect_used)]

mod refusals;

use loader::constants::{
    DT_INIT, DT_NULL, ET_SCE_DYNAMIC, ET_SCE_DYNEXEC, PF_X, PT_LOAD, PT_SCE_PROC_PARAM, PT_TLS,
    SHN_UNDEF,
};
use loader::model::{
    DynamicInfo, ElfImage, Generation, Relocation, SceIdentifier, Segment, Symbol,
};
use relinker::constants::{LATE_UNBOUND, LATE_UNBOUND_MARGIN, LATE_UNBOUND_STEP};
use relinker::{ImportResolution, ModuleInput, NativePackage, RelinkInput, build, build_lift};

const DATA: u64 = 0x4000;

fn segment(kind: u32, flags: u32, offset: u64, address: u64, size: u64) -> Segment {
    Segment {
        kind,
        flags,
        offset,
        address,
        file_size: size,
        memory_size: size,
        alignment: 0x10,
    }
}

/// A module with code, a TLS block and data, whose `DT_INIT` is its first byte.
fn module(path: &str, late: bool) -> ModuleInput {
    let main = path == "eboot.bin";
    let library = SceIdentifier {
        id: "L".to_owned(),
        name: "libLate".to_owned(),
    };
    ModuleInput {
        path: path.to_owned(),
        main,
        late,
        bytes: vec![0xc3; 0x200],
        image: ElfImage {
            file: path.to_owned(),
            elf_type: if main { ET_SCE_DYNEXEC } else { ET_SCE_DYNAMIC },
            entry: 0,
            segments: vec![
                segment(PT_LOAD, 4 | PF_X, 0, 0, 0x100),
                segment(PT_LOAD, 6, 0x100, DATA, 0x100),
                segment(PT_TLS, 4, 0x100, DATA, 0x20),
            ],
            dynamic: DynamicInfo {
                entries: vec![(DT_INIT, 0), (DT_NULL, 0)],
                import_libraries: vec![library.clone()],
                export_libraries: vec![library.clone()],
                import_modules: vec![library.clone()],
                export_modules: vec![library],
                ..DynamicInfo::default()
            },
            eh_frame_roots: Vec::new(),
            cies: Vec::new(),
            fdes: Vec::new(),
        },
        code_extents: Vec::new(),
        protected_targets: Vec::new(),
    }
}

/// Adds a symbol, at `value` if it is exported. An imported one gets a slot at `slot`.
fn symbol(module: &mut ModuleInput, nid: &str, kind: u8, value: Option<u64>, slot: u64) {
    let dynamic = &mut module.image.dynamic;
    if value.is_none() {
        dynamic.relocations.push(Relocation {
            offset: slot,
            symbol: dynamic.symbols.len() as u32,
            kind: if kind == 2 { 7 } else { 6 },
            addend: Some(0x10),
        });
    }
    dynamic.symbols.push(Symbol {
        name: format!("{nid}#L#L"),
        value: value.unwrap_or(0),
        size: 0x20,
        binding: 1,
        kind,
        section: if value.is_some() { 1 } else { SHN_UNDEF },
    });
}

/// The main program imports a function and two objects from the late module `Media/a.prx`.
fn title(late: bool) -> RelinkInput {
    let mut main = module("eboot.bin", false);
    let libc = module("sce_module/libc.prx", false);
    let mut modules = vec![libc.clone()];
    if late {
        let mut a = module("Media/a.prx", true);
        for (nid, kind, slot) in [("FUNCTION", 2, 0), ("OBJECT1", 1, 8), ("OBJECT2", 1, 16)] {
            symbol(&mut a, nid, kind, Some(0x10 + slot), 0);
            symbol(&mut main, nid, kind, None, DATA + slot);
        }
        // its own import of its own export is bound in the build
        symbol(&mut a, "FUNCTION", 2, None, DATA + 0x40);
        modules.push(a);
    }
    modules.insert(0, main);
    RelinkInput {
        generation: Generation::Ps5,
        title: "Late".to_owned(),
        title_id: "TEST00010".to_owned(),
        modules,
    }
}

fn built(input: &RelinkInput) -> NativePackage {
    build_lift(input).expect("builds")
}

fn refused(input: &RelinkInput) -> String {
    build_lift(input).expect_err("refused").to_string()
}

fn module_bytes(package: &NativePackage, name: &str) -> Vec<u8> {
    let file = package.files.iter().find(|file| file.name == name);
    file.expect(name).bytes.clone()
}

/// The word that an image file holds for a mapped address: each segment has a header of 32
/// bytes, and after its bytes 16 for each range that was patched.
fn word(package: &NativePackage, index: usize, address: u64) -> u64 {
    let bytes = module_bytes(package, &format!("modules/{index:04}.image"));
    let read = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().expect("word"));
    let mut at = 28;
    let mut found = None;
    for _ in 0..u32::from_le_bytes(bytes[24..28].try_into().expect("count")) {
        let (start, size) = (read(at), read(at + 8));
        let patched = u32::from_le_bytes(bytes[at + 28..at + 32].try_into().expect("ranges"));
        if found.is_none() && (start..start + size).contains(&address) {
            found = Some(read(at + 32 + (address - start) as usize));
        }
        at += 32 + size as usize + patched as usize * 16;
    }
    found.expect("a mapped address")
}

#[test]
fn late_modules_move_no_other_and_do_not_start_with_the_program() {
    let (without, with) = (built(&title(false)), built(&title(true)));
    let (old, new) = (&without.manifest, &with.manifest);
    for (left, right) in old.modules.iter().zip(&new.modules) {
        assert_eq!(left.selected_base, right.selected_base, "{}", left.path);
        assert_eq!(left.tls, right.tls, "{}", left.path);
        assert!(right.late.is_none());
    }
    let late = new.modules.last().expect("late");
    assert_eq!(late.path, "Media/a.prx");
    assert_eq!(late.late.as_ref().map(|late| &late.refused), Some(&None));
    assert!(late.selected_base > new.modules[1].selected_base);
    assert_eq!(late.initializer, Some(late.selected_base));
    assert_eq!(old.runtime.initializers, new.runtime.initializers);
    assert_eq!(old.runtime.finalizers, new.runtime.finalizers);
    // a title without any says nothing of them
    let text = String::from_utf8(module_bytes(&without, "manifest.json")).expect("text");
    assert!(!text.contains("\"late\"") && !text.contains("deferred"));
    assert_eq!(
        module_bytes(&without, "modules/0001.image"),
        module_bytes(&with, "modules/0001.image")
    );
}

#[test]
fn what_is_imported_from_a_late_module_waits_for_it() {
    let package = built(&title(true));
    let base = package.manifest.modules[0].selected_base;
    let imports = &package.manifest.imports;
    for import in imports.iter().filter(|one| one.requester == "eboot.bin") {
        assert_eq!(import.resolution, ImportResolution::Deferred);
        assert_eq!(import.provider.as_deref(), Some("Media/a.prx"));
    }
    let own = imports.iter().find(|one| one.requester == "Media/a.prx");
    let own = own.expect("its own");
    assert_eq!(own.resolution, ImportResolution::BundledGuest);
    // each object has its own step, where nothing is mapped, and its addend stays in the object
    for index in 0..2 {
        let first = LATE_UNBOUND.start + LATE_UNBOUND_MARGIN;
        let value = first + index * LATE_UNBOUND_STEP + 0x10;
        assert_eq!(word(&package, 0, base + DATA + 8 + index * 8), value);
    }
}

#[test]
fn the_native_backend_leaves_late_modules_out() {
    let mut input = title(true);
    input.modules[0].image.dynamic = module("eboot.bin", false).image.dynamic;
    let package = build(&input).expect("builds");
    let paths = package.manifest.modules.iter().map(|one| one.path.as_str());
    assert_eq!(
        paths.collect::<Vec<_>>(),
        ["eboot.bin", "sce_module/libc.prx"]
    );
}
