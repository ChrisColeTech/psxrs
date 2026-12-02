use loader::constants::{ET_SCE_EXEC, PF_X, PT_LOAD};
use loader::model::{DynamicInfo, ElfImage, Generation, Segment};
use relinker::{CodeExtent, ModuleInput, RelinkInput};

fn input(code: Vec<u8>, protected_targets: Vec<u64>) -> RelinkInput {
    let address = 0x40_0000;
    let mut decoder =
        iced_x86::Decoder::with_ip(64, &code, address, iced_x86::DecoderOptions::NONE);
    let mut code_extents = Vec::new();
    while decoder.can_decode() {
        let instruction = decoder.decode();
        code_extents.push(CodeExtent {
            address: instruction.ip(),
            size: instruction.len(),
        });
    }
    let image = ElfImage {
        file: "eboot.bin".to_owned(),
        elf_type: ET_SCE_EXEC,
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
        dynamic: DynamicInfo::default(),
        eh_frame_roots: Vec::new(),
        cies: Vec::new(),
        fdes: Vec::new(),
    };
    RelinkInput {
        generation: Generation::Ps5,
        title: "Block fixture".to_owned(),
        title_id: "TESTBLOCK".to_owned(),
        modules: vec![ModuleInput {
            path: "eboot.bin".to_owned(),
            main: true,
            late: false,
            bytes: code,
            image,
            code_extents,
            protected_targets,
        }],
    }
}

#[test]
fn short_clzero_absorbs_and_relocates_a_safe_follower() {
    let package = relinker::build(&input(
        vec![0x0F, 0x01, 0xFC, 0x48, 0x83, 0xC0, 0x40, 0xC3],
        vec![0x40_0000],
    ))
    .expect("block copy");
    let patch = package
        .manifest
        .patches
        .iter()
        .find(|patch| patch.class == "amd-only")
        .expect("CLZERO patch");
    assert_eq!(patch.action, "static-block-copy");
    assert!(patch.replacement.starts_with("e9"));
    assert_eq!(package.manifest.fallbacks.len(), 1);
    assert_eq!(package.manifest.fallbacks[0].class, "generated-code");
}

#[test]
fn short_site_refuses_to_absorb_a_branch_target() {
    let error = relinker::build(&input(
        vec![0x0F, 0x01, 0xFC, 0x48, 0x83, 0xC0, 0x40, 0xC3],
        vec![0x40_0000, 0x40_0003],
    ))
    .expect_err("protected follower must be refused");
    assert_eq!(error.field, "patch window");
    assert!(error.detail.contains("protected-target-safe"));
}
