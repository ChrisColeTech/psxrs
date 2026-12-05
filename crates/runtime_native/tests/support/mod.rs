#![allow(clippy::expect_used, dead_code)]

use std::collections::BTreeMap;

use relinker::{
    ExportManifest, FallbackManifest, ImportPlan, ImportResolution, ModuleManifest, NativeManifest,
    PatchManifest, RuntimeHooks, SegmentManifest,
};
use runtime_native::{LoadedPackage, PackageFiles, SyntheticHooks, load_package};
use sha2::{Digest, Sha256};

pub const BASE: u64 = 0x0000_0600_0000_0000;
pub const INIT: u64 = BASE;
pub const FINI: u64 = BASE + 0x10;
pub const TLS: u64 = BASE + 0x20;
pub const MAIN: u64 = BASE + 0x30;
pub const THREAD: u64 = BASE + 0x40;
pub const CALLBACK: u64 = BASE + 0x50;
pub const RED_ZONE: u64 = BASE + 0x60;

pub fn files() -> PackageFiles {
    let mut code = vec![0x90; 0x1000];
    for (offset, value) in [(0, 1), (0x10, 2), (0x20, 3), (0x50, 5)] {
        code[offset..offset + 6].copy_from_slice(&[0xB8, value, 0, 0, 0, 0xC3]);
    }
    code[0x40..0x4d].copy_from_slice(&[
        0xBF, 13, 0, 0, 0, // mov edi, 13
        0xB8, 42, 0, 0, 0, // mov eax, 42
        0x0F, 0x0B, // R1 runtime-dispatch trap
        0xC3,
    ]);
    code[0x30..0x33].copy_from_slice(&[0x31, 0xC0, 0xC3]);
    code[0x60..0x68].copy_from_slice(&[0x48, 0x89, 0x44, 0x24, 0xF8, 0x31, 0xC0, 0xC3]);
    let mut image = Vec::new();
    image.extend_from_slice(b"PSXNAT3\0");
    image.extend_from_slice(&BASE.to_le_bytes());
    image.extend_from_slice(&MAIN.to_le_bytes());
    image.extend_from_slice(&1u32.to_le_bytes());
    image.extend_from_slice(&BASE.to_le_bytes());
    image.extend_from_slice(&(code.len() as u64).to_le_bytes());
    image.extend_from_slice(&(code.len() as u64).to_le_bytes());
    image.extend_from_slice(&7u32.to_le_bytes());
    image.extend_from_slice(&0u32.to_le_bytes());
    image.extend_from_slice(&code);
    let manifest = manifest(hash(&image));
    let manifest = manifest.to_json().expect("serialize fixture manifest");
    PackageFiles {
        manifest,
        modules: BTreeMap::from([("modules/0000.image".to_owned(), image)]),
    }
}

pub fn package() -> LoadedPackage {
    load_package(&files()).expect("load fixture package")
}

pub fn hooks() -> SyntheticHooks {
    SyntheticHooks {
        initializers: vec![INIT],
        finalizers: vec![FINI],
        tls_callbacks: vec![TLS],
        main: MAIN,
        thread_entry: THREAD,
        callback: CALLBACK,
        red_zone_leaf: RED_ZONE,
        thread_count: 2,
        stack_size: 1024 * 1024,
        host_library: "libFixture".to_owned(),
        host_nid: "NID_HOST".to_owned(),
        raw_trap: "syscall".to_owned(),
        raw_number: 42,
    }
}

fn manifest(sha256: String) -> NativeManifest {
    NativeManifest {
        schema: 1,
        backend: "native".to_owned(),
        console: "PS4".to_owned(),
        title: "R2 Synthetic".to_owned(),
        title_id: "R2TEST001".to_owned(),
        image_sha256: String::new(),
        modules: vec![ModuleManifest {
            path: "eboot.bin".to_owned(),
            main: true,
            original_base: BASE,
            selected_base: BASE,
            entry: MAIN,
            tls_slot: Some(BASE + 0x800),
            tls: None,
            initializer: Some(INIT),
            finalizer: Some(FINI),
            output: "modules/0000.image".to_owned(),
            sha256,
            segments: vec![SegmentManifest {
                address: BASE,
                size: 0x1000,
                flags: 7,
            }],
            eh_frame: None,
            late: None,
        }],
        exports: vec![ExportManifest {
            module: "eboot.bin".to_owned(),
            library: "libFixture".to_owned(),
            nid: "NID_GUEST".to_owned(),
            address: THREAD,
        }],
        imports: vec![
            ImportPlan {
                requester: "eboot.bin".to_owned(),
                slot: BASE + 0x800,
                nid: "NID_GUEST".to_owned(),
                library: "libFixture".to_owned(),
                resolution: ImportResolution::BundledGuest,
                provider: Some("eboot.bin".to_owned()),
                symbol_kind: 2,
                relocation_kind: 7,
                addend: 0,
            },
            ImportPlan {
                requester: "eboot.bin".to_owned(),
                slot: BASE + 0x808,
                nid: "NID_HOST".to_owned(),
                library: "libFixture".to_owned(),
                resolution: ImportResolution::Missing,
                provider: None,
                symbol_kind: 2,
                relocation_kind: 7,
                addend: 0,
            },
        ],
        patches: vec![PatchManifest {
            module: "eboot.bin".to_owned(),
            address: THREAD + 10,
            size: 2,
            class: "raw-system".to_owned(),
            action: "runtime-dispatch".to_owned(),
            original: "0f05".to_owned(),
            replacement: "0f0b".to_owned(),
        }],
        fallbacks: vec![FallbackManifest {
            class: "generated-code".to_owned(),
            reason: "synthetic generated code".to_owned(),
            veh_class: "unknown-illegal-instruction".to_owned(),
        }],
        runtime: RuntimeHooks {
            initializers: vec![INIT],
            finalizers: vec![FINI],
            tls_callbacks: vec![TLS],
            main: MAIN,
            thread_entry: Some(THREAD),
            callback: Some(CALLBACK),
            red_zone_leaf: Some(RED_ZONE),
            process_parameters: None,
            main_stack_size: 1024 * 1024,
            boundary: None,
            guest: Default::default(),
        },
    }
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
