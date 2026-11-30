#![allow(clippy::expect_used)]

use translator::{EmitOptions, decode_function, emit_chunks};

fn emitted(bytes: &[u8]) -> String {
    let mut code = bytes.to_vec();
    code.push(0xc3);
    let function = decode_function("store", &code, 0x7000, 0x7000 + code.len() as u64)
        .expect("decode instruction");
    emit_chunks(&[function], &EmitOptions::default())
        .expect("emit instruction")
        .remove(0)
        .c
}

/// A vector store moves as many bytes as its source register holds: a `ymm` store is 32 bytes.
/// Neptunia x Senran Kagura passes a 32-byte iterator on the stack with
/// `vmovups ymmword ptr [rsp], ymm0`; only its low half was stored, and the callee read a stale
/// pointer from the upper half.
#[test]
fn stores_take_their_width_from_the_source_register() {
    for (bytes, width) in [
        (vec![0xc5, 0xfc, 0x11, 0x04, 0x24], 32), // vmovups [rsp],ymm0
        (vec![0xc5, 0xf8, 0x11, 0x04, 0x24], 16), // vmovups [rsp],xmm0
        (vec![0xc5, 0xfc, 0x29, 0x00], 32),       // vmovaps [rax],ymm0
        (vec![0xc5, 0xfd, 0x7f, 0x08], 32),       // vmovdqa [rax],ymm1
        (vec![0xc5, 0xfe, 0x7f, 0x08], 32),       // vmovdqu [rax],ymm1
        (vec![0xc5, 0xfd, 0x11, 0x00], 32),       // vmovupd [rax],ymm0
        (vec![0xc5, 0xfc, 0x2b, 0x00], 32),       // vmovntps [rax],ymm0
        (vec![0xc5, 0xfd, 0xe7, 0x00], 32),       // vmovntdq [rax],ymm0
        (vec![0x0f, 0x11, 0x04, 0x24], 16),       // movups [rsp],xmm0
    ] {
        let c = emitted(&bytes);
        let line = c
            .lines()
            .find(|line| line.starts_with("lx_vec_move("))
            .expect("a vector move");
        assert!(
            line.ends_with(&format!(",{width},0);")),
            "{bytes:02x?} expected {width} bytes: {line}"
        );
    }
}

/// A register destination still decides the width of a load.
#[test]
fn loads_take_their_width_from_the_destination_register() {
    let c = emitted(&[0xc5, 0xfc, 0x10, 0x04, 0x24]); // vmovups ymm0,[rsp]
    assert!(c.contains(",32,0);"), "{c}");
    let c = emitted(&[0xc5, 0xf8, 0x10, 0x04, 0x24]); // vmovups xmm0,[rsp]
    assert!(c.contains(",16,1);"), "{c}");
}
