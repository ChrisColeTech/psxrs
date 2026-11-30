#![allow(clippy::expect_used)]

use translator::{EmitOptions, decode_function, emit_chunks};

fn emitted(bytes: &[u8]) -> String {
    let function = decode_function("unpack", bytes, 0x7000, 0x7000 + bytes.len() as u64)
        .expect("decode instruction");
    emit_chunks(&[function], &EmitOptions::default())
        .expect("emit instruction")
        .remove(0)
        .c
}

/// Every unpack interleaves lanes of its own width: `bw` 1, `wd` 2, `dq`/`ps` 4, `qdq`/`pd` 8.
#[test]
fn unpacks_interleave_their_own_lane_width() {
    for (bytes, width) in [
        (vec![0x66, 0x0f, 0x60, 0xc1], 1), // punpcklbw xmm0,xmm1
        (vec![0x66, 0x0f, 0x61, 0xc1], 2), // punpcklwd
        (vec![0x66, 0x0f, 0x62, 0xc1], 4), // punpckldq
        (vec![0x66, 0x0f, 0x6c, 0xc1], 8), // punpcklqdq
        (vec![0x66, 0x0f, 0x6d, 0xc1], 8), // punpckhqdq
        (vec![0x0f, 0x14, 0xc1], 4),       // unpcklps
        (vec![0x66, 0x0f, 0x14, 0xc1], 8), // unpcklpd
        (vec![0x66, 0x0f, 0x15, 0xc1], 8), // unpckhpd
        (vec![0xc5, 0xf1, 0x6c, 0xc0], 8), // vpunpcklqdq xmm0,xmm1,xmm0 (Peach Beach Splash libc)
    ] {
        let mut code = bytes.clone();
        code.push(0xc3);
        let c = emitted(&code);
        assert!(
            c.contains(&format!(",16,{width},0,")),
            "{bytes:02x?} expected width {width}: {c}"
        );
    }
}
