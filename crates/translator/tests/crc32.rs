#![allow(clippy::expect_used)]

use translator::{EmitOptions, decode_function, emit_chunks};

fn emitted(bytes: &[u8]) -> String {
    let function = decode_function("crc32", bytes, 0x7000, 0x7000 + bytes.len() as u64)
        .expect("decode instruction");
    emit_chunks(&[function], &EmitOptions::default())
        .expect("emit instruction")
        .remove(0)
        .c
}

/// `crc32` (Neptunia x Senran Kagura's libSceJobManager) lowers to the CRC-32C byte loop over the
/// source's width, accumulating into the destination's low 32 bits.
#[test]
fn crc32_accumulates_each_source_byte() {
    // crc32 eax,cl / crc32 rax,rcx
    for (bytes, count) in [
        (vec![0xf2, 0x0f, 0x38, 0xf0, 0xc1, 0xc3], 1),
        (vec![0xf2, 0x48, 0x0f, 0x38, 0xf1, 0xc1, 0xc3], 8),
    ] {
        let c = emitted(&bytes);
        assert!(c.contains("0x82F63B78u"), "{c}");
        assert!(c.contains(&format!("k<{count};")), "{c}");
        assert!(!c.contains("lx_unsupported(c,0x7000ull"), "{c}");
    }
}
