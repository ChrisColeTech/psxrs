#![allow(clippy::expect_used)]

use std::path::Path;

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind};
use sha2::{Digest, Sha256};

const MODULE: &str = "sce_module/libSceFios2.prx";
const HASH: &str = "34473f2bc6f3f0160cb8f43f7898d2a43d8eee1aaf2bda69df40ea82173f7246";
const SOURCE: u64 = 0x1cdb5;
const TARGET: u64 = 0x1cdb7;
const LOOP_TARGET: u64 = 0x1cd90;
const FORMAT_TARGET: u64 = 0x1cdd7;
const SPECIFIER_TARGET: u64 = 0x1ca83;
const THREAD_FOUR_TARGET: u64 = 0x1c941;

#[test]
fn infamous_fios_dispatch_target_is_hash_qualified_code() {
    let Ok(root) = std::env::var("PSXRS_DUMP_PS4_FOLDER") else {
        return;
    };
    let source = package::open_executables(Path::new(&root)).expect("executables");
    let module = source
        .files
        .iter()
        .find(|file| file.path == MODULE)
        .expect("Fios module");
    let hash: String = Sha256::digest(&module.bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(hash, HASH);
    let image = loader::formats::parse(&module.path, &module.bytes).expect("ELF");

    let source_bytes =
        loader::formats::address::virtual_bytes(&image, &module.bytes, SOURCE, 2, "X5 jump")
            .expect("source bytes");
    let instruction = Decoder::with_ip(64, source_bytes, SOURCE, DecoderOptions::NONE).decode();
    assert_eq!(instruction.mnemonic(), Mnemonic::Jmp);
    assert_eq!(instruction.op0_kind(), OpKind::Register);
    assert!(image.executable_segment(TARGET).is_some());
    let cfg = loader::analysis::cfg::analyze_function(&image, &module.bytes, TARGET).expect("CFG");
    assert!(cfg.code_extents.contains_key(&TARGET));
    assert!(image.executable_segment(LOOP_TARGET).is_some());
    let loop_cfg = loader::analysis::cfg::analyze_function(&image, &module.bytes, LOOP_TARGET)
        .expect("loop CFG");
    assert!(loop_cfg.code_extents.contains_key(&LOOP_TARGET));
    assert!(image.executable_segment(FORMAT_TARGET).is_some());
    let format_cfg = loader::analysis::cfg::analyze_function(&image, &module.bytes, FORMAT_TARGET)
        .expect("format CFG");
    assert!(format_cfg.code_extents.contains_key(&FORMAT_TARGET));
    assert!(image.executable_segment(SPECIFIER_TARGET).is_some());
    let specifier_cfg =
        loader::analysis::cfg::analyze_function(&image, &module.bytes, SPECIFIER_TARGET)
            .expect("specifier CFG");
    assert!(specifier_cfg.code_extents.contains_key(&SPECIFIER_TARGET));
    assert!(image.executable_segment(THREAD_FOUR_TARGET).is_some());
    let thread_four_cfg =
        loader::analysis::cfg::analyze_function(&image, &module.bytes, THREAD_FOUR_TARGET)
            .expect("thread four CFG");
    assert!(
        thread_four_cfg
            .code_extents
            .contains_key(&THREAD_FOUR_TARGET)
    );
}
