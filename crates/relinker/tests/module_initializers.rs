#![allow(clippy::expect_used)]

use loader::constants::{DT_FINI, DT_INIT, DT_NULL, ET_SCE_DYNAMIC, ET_SCE_EXEC, PF_X, PT_LOAD};
use loader::model::{DynamicInfo, ElfImage, Generation, Segment};
use relinker::{CodeExtent, ModuleInput, RelinkInput};

/// A module of `ret` bytes whose dynamic table holds `entries` (DT_NULL appended).
fn module(path: &str, main: bool, entries: &[(i64, u64)]) -> ModuleInput {
    let address = if main { 0x40_0000 } else { 0 };
    let code = vec![0xC3; 0x40];
    let mut table = entries.to_vec();
    table.push((DT_NULL, 0));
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
            dynamic: DynamicInfo {
                entries: table,
                ..DynamicInfo::default()
            },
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

fn input() -> RelinkInput {
    RelinkInput {
        generation: Generation::Ps4,
        title: "Synthetic Initializers".to_owned(),
        title_id: "TEST00002".to_owned(),
        modules: vec![
            module("eboot.bin", true, &[]),
            module(
                "sce_module/libz.prx",
                false,
                &[(DT_INIT, 0x20), (DT_FINI, 0x30)],
            ),
            module(
                "sce_module/libc.prx",
                false,
                &[(DT_INIT, 0), (DT_FINI, 0x10)],
            ),
            module("sce_module/libnone.prx", false, &[]),
        ],
    }
}

fn base(package: &relinker::NativePackage, path: &str) -> u64 {
    package
        .manifest
        .modules
        .iter()
        .find(|module| module.path == path)
        .expect("module")
        .selected_base
}

/// PS4 modules carry `DT_INIT = 0` (the init routine is the module's first byte); a present tag
/// is an initializer even at 0, and a module without the tag has none.
#[test]
fn present_zero_init_tag_is_the_module_base() {
    let package = relinker::build(&input()).expect("build");
    let libc = base(&package, "sce_module/libc.prx");
    let libz = base(&package, "sce_module/libz.prx");
    let modules = &package.manifest.modules;
    let find = |path: &str| {
        modules
            .iter()
            .find(|module| module.path == path)
            .expect(path)
    };
    assert_eq!(find("sce_module/libc.prx").initializer, Some(libc));
    assert_eq!(find("sce_module/libz.prx").initializer, Some(libz + 0x20));
    assert_eq!(find("sce_module/libnone.prx").initializer, None);
    assert_eq!(find("sce_module/libnone.prx").finalizer, None);
}

/// Initializers run libc first, then by path; finalizers are each module's own DT_FINI in the
/// same order (the runtime calls them in reverse), never the initializer addresses.
#[test]
fn initializers_put_libc_first_and_finalizers_are_fini_tags() {
    let package = relinker::build(&input()).expect("build");
    let libc = base(&package, "sce_module/libc.prx");
    let libz = base(&package, "sce_module/libz.prx");
    let hooks = &package.manifest.runtime;
    assert_eq!(hooks.initializers, vec![libc, libz + 0x20]);
    assert_eq!(hooks.finalizers, vec![libc + 0x10, libz + 0x30]);
}
