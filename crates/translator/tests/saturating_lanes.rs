#![allow(clippy::expect_used)]

use translator::{EmitOptions, decode_function, emit_chunks};

fn emitted(bytes: &[u8]) -> String {
    let function = decode_function("lanes", bytes, 0x7000, 0x7000 + bytes.len() as u64)
        .expect("decode instruction");
    emit_chunks(&[function], &EmitOptions::default())
        .expect("emit instruction")
        .remove(0)
        .c
}

/// Peach Beach Splash's strong functions use `vpaddsw`, `vpsubsw` and `vaddsubpd`, and libc
/// `sfence`; each lowers instead of refusing the build.
#[test]
fn signed_saturating_lanes_lower_with_width_and_direction() {
    // paddsw xmm0,xmm1 / psubsw xmm0,xmm1 / paddsb xmm0,xmm1 / psubsb xmm0,xmm1
    for (bytes, width, sub) in [
        ([0x66, 0x0f, 0xed, 0xc1], 2, 0),
        ([0x66, 0x0f, 0xe9, 0xc1], 2, 1),
        ([0x66, 0x0f, 0xec, 0xc1], 1, 0),
        ([0x66, 0x0f, 0xe8, 0xc1], 1, 1),
    ] {
        let mut code = bytes.to_vec();
        code.push(0xc3);
        let c = emitted(&code);
        assert!(c.contains(&format!(",16,{width},{sub},0);")), "{c}");
        assert!(c.contains("lx_vec_adds(c,0,"), "{c}");
    }
    // vpaddsw ymm0,ymm1,ymm2 (VEX.256): 32 bytes, no upper clear
    let wide = emitted(&[0xc5, 0xf5, 0xed, 0xc2, 0xc3]);
    assert!(wide.contains(",32,2,0,0);"), "{wide}");
    // vpsubsw xmm0,xmm1,xmm2 (VEX.128): 16 bytes and the upper half cleared
    let narrow = emitted(&[0xc5, 0xf1, 0xe9, 0xc2, 0xc3]);
    assert!(narrow.contains(",16,2,1,1);"), "{narrow}");
}

/// Tetris Forever uses `vpsubusb` and `vpsubusw`.
#[test]
fn unsigned_saturating_lanes_lower_with_width_and_direction() {
    // paddusb / paddusw / psubusb / psubusw xmm0,xmm1
    for (opcode, width, sub) in [(0xdc, 1, 0), (0xdd, 2, 0), (0xd8, 1, 1), (0xd9, 2, 1)] {
        let c = emitted(&[0x66, 0x0f, opcode, 0xc1, 0xc3]);
        assert!(c.contains("lx_vec_addus(c,0,"), "{c}");
        assert!(c.contains(&format!(",16,{width},{sub},0);")), "{c}");
    }
    // vpsubusb ymm0,ymm1,ymm2 keeps 32 bytes; vpsubusw xmm0,xmm1,xmm2 clears the upper half
    let wide = emitted(&[0xc5, 0xf5, 0xd8, 0xc2, 0xc3]);
    assert!(wide.contains(",32,1,1,0);"), "{wide}");
    let narrow = emitted(&[0xc5, 0xf1, 0xd9, 0xc2, 0xc3]);
    assert!(narrow.contains(",16,2,1,1);"), "{narrow}");
}

#[test]
fn addsubpd_uses_double_lanes() {
    // vaddsubpd xmm0,xmm1,xmm2 / addsubps xmm0,xmm1
    let pd = emitted(&[0xc5, 0xf1, 0xd0, 0xc2, 0xc3]);
    assert!(
        pd.contains("lx_vec_addsub(") && pd.contains(",16,8,1);"),
        "{pd}"
    );
    let ps = emitted(&[0xf2, 0x0f, 0xd0, 0xc1, 0xc3]);
    assert!(ps.contains(",16,4,0);"), "{ps}");
}

#[test]
fn sfence_is_an_ordering_barrier() {
    let fence = emitted(&[0x0f, 0xae, 0xf8, 0xc3]);
    assert!(
        fence.contains("__atomic_thread_fence(__ATOMIC_SEQ_CST);"),
        "{fence}"
    );
}
