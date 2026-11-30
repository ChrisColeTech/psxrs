#![allow(clippy::expect_used)]

use std::path::Path;

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind};
use sha2::{Digest, Sha256};

const MODULE: &str = "sce_module/libc.prx";
const HASH: &str = "fa0dd38e38bcaef2dd86efd6d3b48e6348fd80f0384e6beb1b90c1855a43cbaf";
const SOURCE: u64 = 0x19172;
const TABLE: u64 = 0x198f8;
const TARGET: u64 = 0x194a0;

#[test]
fn infamous_thread_jump_target_is_hash_qualified_code() {
    let Ok(root) = std::env::var("PSXRS_DUMP_PS4_FOLDER") else {
        return;
    };
    let source = package::open_executables(Path::new(&root)).expect("executables");
    let module = source
        .files
        .iter()
        .find(|file| file.path == MODULE)
        .expect("libc module");
    let hash: String = Sha256::digest(&module.bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(hash, HASH);
    let image = loader::formats::parse(&module.path, &module.bytes).expect("ELF");

    let source_bytes =
        loader::formats::address::virtual_bytes(&image, &module.bytes, SOURCE, 2, "thread jump")
            .expect("source bytes");
    let instruction = Decoder::with_ip(64, source_bytes, SOURCE, DecoderOptions::NONE).decode();
    assert_eq!(instruction.mnemonic(), Mnemonic::Jmp);
    assert_eq!(instruction.op0_kind(), OpKind::Register);

    let table = loader::formats::address::virtual_bytes(
        &image,
        &module.bytes,
        TABLE,
        33 * 4,
        "thread jump table",
    )
    .expect("table bytes");
    let targets: Vec<u64> = table
        .chunks_exact(4)
        .map(|entry| {
            let offset = i32::from_le_bytes(entry.try_into().expect("table entry"));
            TABLE.wrapping_add_signed(i64::from(offset))
        })
        .collect();
    assert!(targets.contains(&TARGET));
    assert!(
        targets
            .iter()
            .all(|target| image.executable_segment(*target).is_some())
    );

    let target =
        loader::formats::address::virtual_bytes(&image, &module.bytes, TARGET, 8, "thread target")
            .expect("target bytes");
    assert_eq!(target, [0x80, 0x7b, 0x52, 0x6c, 0x0f, 0x84, 0x3e, 0xfc]);
    let cfg = loader::analysis::cfg::analyze_function(&image, &module.bytes, TARGET).expect("CFG");
    assert!(cfg.code_extents.contains_key(&TARGET));
    assert!(image.fdes.iter().any(|fde| {
        fde.start <= SOURCE
            && fde.start <= TARGET
            && fde.start + fde.size > SOURCE
            && fde.start + fde.size > TARGET
    }));
}
