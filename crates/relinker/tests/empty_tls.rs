#![allow(clippy::expect_used)]

//! A module whose PT_TLS header is empty (size 0, alignment 0) has no TLS block. GTA VI's
//! `sce_module/libSceNpCppWebApi.prx` carries such a header; the build refused it with
//! `TLS at 0x1340, alignment: 0` (0x1340 being the main executable's TLS size before it).

use loader::constants::{ET_SCE_DYNAMIC, ET_SCE_EXEC, PF_X, PT_LOAD, PT_TLS};
use loader::model::{DynamicInfo, ElfImage, Generation, Segment};
use relinker::{ModuleInput, RelinkInput};

fn module(path: &str, main: bool, elf_type: u16, tls: Option<(u64, u64)>) -> ModuleInput {
    let address = if main { 0x40_0000 } else { 0 };
    let bytes = vec![0xc3u8; 16];
    let mut segments = vec![Segment {
        kind: PT_LOAD,
        flags: PF_X,
        offset: 0,
        address,
        file_size: bytes.len() as u64,
        memory_size: bytes.len() as u64,
        alignment: 0x1000,
    }];
    if let Some((memory_size, alignment)) = tls {
        segments.push(Segment {
            kind: PT_TLS,
            flags: 4,
            offset: 0,
            address,
            file_size: memory_size.min(8),
            memory_size,
            alignment,
        });
    }
    ModuleInput {
        path: path.to_owned(),
        main,
        late: false,
        bytes,
        image: ElfImage {
            file: path.to_owned(),
            elf_type,
            entry: address,
            segments,
            dynamic: DynamicInfo::default(),
            eh_frame_roots: Vec::new(),
            cies: Vec::new(),
            fdes: Vec::new(),
        },
        code_extents: Vec::new(),
        protected_targets: vec![address],
    }
}

#[test]
fn an_empty_tls_header_is_a_module_without_tls() {
    let main = module("eboot.bin", true, ET_SCE_EXEC, Some((0x1340, 0x10)));
    let empty = module("sce_module/empty.prx", false, ET_SCE_DYNAMIC, Some((0, 0)));
    let last = module(
        "sce_module/last.prx",
        false,
        ET_SCE_DYNAMIC,
        Some((0x20, 8)),
    );
    let package = relinker::build_lift(&RelinkInput {
        generation: Generation::Ps5,
        title: "Empty TLS".to_owned(),
        title_id: "EMPTYTLS0".to_owned(),
        modules: vec![main, empty, last],
    })
    .expect("a module with an empty PT_TLS builds");
    let modules = &package.manifest.modules;
    let tls = |index: usize| modules[index].tls.as_ref();
    assert_eq!(tls(0).map(|tls| tls.offset_from_tcb), Some(-0x1340));
    assert!(tls(1).is_none());
    // The block after the empty one follows the main executable's directly.
    assert_eq!(tls(2).map(|tls| tls.offset_from_tcb), Some(-0x1360));
    assert_eq!(tls(2).map(|tls| tls.module_id), Some(3));
}

#[test]
fn a_sized_tls_block_with_a_bad_alignment_is_still_refused() {
    let main = module("eboot.bin", true, ET_SCE_EXEC, Some((0x40, 0)));
    let result = relinker::build_lift(&RelinkInput {
        generation: Generation::Ps5,
        title: "Bad TLS".to_owned(),
        title_id: "BADTLS000".to_owned(),
        modules: vec![main],
    });
    let message = result.err().map(|error| error.to_string());
    assert!(
        message.as_deref().is_some_and(|m| m.contains("alignment")),
        "{message:?}"
    );
}
