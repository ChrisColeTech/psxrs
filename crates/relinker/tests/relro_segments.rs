#![allow(clippy::expect_used)]

use loader::constants::{DT_NULL, ET_SCE_EXEC, PF_X, PT_LOAD, PT_SCE_RELRO};
use loader::model::{DynamicInfo, ElfImage, Generation, Relocation, Segment, Symbol};
use relinker::{CodeExtent, ModuleInput, RelinkInput};

const R_X86_64_RELATIVE: u32 = 8;

/// An executable whose relocation lands in a `PT_SCE_RELRO` segment (Peach Beach Splash's
/// eboot relocates `0x898010`, inside its RELRO data): `ret` code at 0x400000, eight RELRO
/// bytes at 0x401000 holding a RELATIVE slot.
fn module() -> ModuleInput {
    let mut bytes = vec![0xC3; 0x40];
    bytes.extend([0u8; 8]);
    let segment = |kind, flags, offset, address, size| Segment {
        kind,
        flags,
        offset,
        address,
        file_size: size,
        memory_size: size,
        alignment: 0x1000,
    };
    ModuleInput {
        path: "eboot.bin".to_owned(),
        main: true,
        late: false,
        bytes,
        image: ElfImage {
            file: "eboot.bin".to_owned(),
            elf_type: ET_SCE_EXEC,
            entry: 0x40_0000,
            segments: vec![
                segment(PT_LOAD, PF_X, 0, 0x40_0000, 0x40),
                segment(PT_SCE_RELRO, 4, 0x40, 0x40_1000, 8),
            ],
            dynamic: DynamicInfo {
                entries: vec![(DT_NULL, 0)],
                // The null symbol every ELF symbol table starts with.
                symbols: vec![Symbol {
                    name: String::new(),
                    value: 0,
                    size: 0,
                    binding: 0,
                    kind: 0,
                    section: 0,
                }],
                relocations: vec![Relocation {
                    offset: 0x40_1000,
                    symbol: 0,
                    kind: R_X86_64_RELATIVE,
                    addend: Some(0x40_0010),
                }],
                ..DynamicInfo::default()
            },
            eh_frame_roots: Vec::new(),
            cies: Vec::new(),
            fdes: Vec::new(),
        },
        code_extents: (0..0x40)
            .map(|offset| CodeExtent {
                address: 0x40_0000 + offset,
                size: 1,
            })
            .collect(),
        protected_targets: vec![0x40_0000],
    }
}

#[test]
fn a_relocation_in_a_relro_segment_is_applied() {
    let input = RelinkInput {
        generation: Generation::Ps4,
        title: "Synthetic RELRO".to_owned(),
        title_id: "TEST00004".to_owned(),
        modules: vec![module()],
    };
    relinker::build(&input).expect("a RELRO relocation relinks");
}

#[test]
fn relro_bytes_are_part_of_the_virtual_image() {
    let module = module();
    let (base, image) =
        loader::formats::virtual_image::virtual_image("eboot.bin", &module.image, &module.bytes)
            .expect("image");
    assert_eq!(base, 0x40_0000);
    assert_eq!(image.len(), 0x1008);
}
