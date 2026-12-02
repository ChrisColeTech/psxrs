use loader::constants::{ET_SCE_DYNAMIC, ET_SCE_EXEC, PF_X, PT_LOAD, PT_TLS};
use loader::model::{DynamicInfo, ElfImage, Generation, Relocation, Segment, Symbol};
use relinker::{ModuleInput, RelinkInput};

#[test]
fn standard_tls_module_id_relocation_is_applied_offline() {
    let main = module("eboot.bin", true, ET_SCE_EXEC, vec![0xc3]);
    let mut library = module("sce_module/test.prx", false, ET_SCE_DYNAMIC, vec![0x90; 16]);
    library.image.segments.push(Segment {
        kind: PT_TLS,
        flags: 4,
        offset: 0,
        address: 0,
        file_size: 8,
        memory_size: 8,
        alignment: 8,
    });
    library.image.dynamic.symbols.push(Symbol {
        binding: 1,
        name: String::new(),
        value: 0,
        size: 0,
        kind: 1,
        section: 1,
    });
    library.image.dynamic.relocations.push(Relocation {
        offset: 0,
        symbol: 0,
        kind: 16,
        addend: Some(0),
    });
    library.image.dynamic.relocations.push(Relocation {
        offset: 8,
        symbol: 0,
        kind: 18,
        addend: Some(0),
    });
    let package = relinker::build(&RelinkInput {
        generation: Generation::Ps4,
        title: "TLS".to_owned(),
        title_id: "TLSTEST".to_owned(),
        modules: vec![main, library],
    })
    .expect("TLS relocation");
    let module = package
        .files
        .iter()
        .find(|file| file.name == "modules/0001.image")
        .expect("PRX output");
    assert_eq!(&module.bytes[60..68], &2u64.to_le_bytes());
    assert_eq!(&module.bytes[68..76], &(-8i64 as u64).to_le_bytes());
}

#[test]
fn fixed_main_relative_relocation_uses_zero_load_bias() {
    let mut main = module("eboot.bin", true, ET_SCE_EXEC, vec![0x90; 8]);
    main.image.dynamic.symbols.push(Symbol {
        binding: 1,
        name: String::new(),
        value: 0,
        size: 0,
        kind: 1,
        section: 1,
    });
    main.image.dynamic.relocations.push(Relocation {
        offset: 0x40_0000,
        symbol: 0,
        kind: 8,
        addend: Some(0x1234),
    });
    let package = relinker::build(&RelinkInput {
        generation: Generation::Ps4,
        title: "Relative".to_owned(),
        title_id: "RELTEST".to_owned(),
        modules: vec![main],
    })
    .expect("relative relocation");
    let module = package
        .files
        .iter()
        .find(|file| file.name == "modules/0000.image")
        .expect("main output");
    assert_eq!(&module.bytes[60..68], &0x1234u64.to_le_bytes());
}

#[test]
fn entry_call_after_dt_init_is_recorded_as_main_boundary() {
    let mut code = vec![0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x53, 0x50];
    code.extend_from_slice(&[0xe8, 0x31, 0, 0, 0]);
    code.extend_from_slice(&[0xe8, 0x6c, 0, 0, 0]);
    code.resize(0x100, 0x90);
    let mut main = module("eboot.bin", true, ET_SCE_EXEC, code);
    main.image.dynamic.entries = vec![(loader::constants::DT_INIT, 0x40_0040)];
    let package = relinker::build(&RelinkInput {
        generation: Generation::Ps4,
        title: "Boundary".to_owned(),
        title_id: "BOUNDARY".to_owned(),
        modules: vec![main],
    })
    .expect("boundary build");
    let boundary = package.manifest.runtime.boundary.expect("main boundary");
    assert_eq!(boundary.callsite, 0x40_000f);
    assert_eq!(boundary.address, 0x40_0080);
}

fn module(path: &str, main: bool, elf_type: u16, bytes: Vec<u8>) -> ModuleInput {
    let address = if main { 0x40_0000 } else { 0 };
    ModuleInput {
        path: path.to_owned(),
        main,
        late: false,
        bytes: bytes.clone(),
        image: ElfImage {
            file: path.to_owned(),
            elf_type,
            entry: address,
            segments: vec![Segment {
                kind: PT_LOAD,
                flags: PF_X,
                offset: 0,
                address,
                file_size: bytes.len() as u64,
                memory_size: bytes.len() as u64,
                alignment: 0x1000,
            }],
            dynamic: DynamicInfo::default(),
            eh_frame_roots: Vec::new(),
            cies: Vec::new(),
            fdes: Vec::new(),
        },
        code_extents: Vec::new(),
        protected_targets: vec![address],
    }
}
