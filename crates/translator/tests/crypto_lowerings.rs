#![allow(clippy::expect_used)]

//! The crypto extensions are lowered, not refused (GTA VI: 2,708 sites). The default run checks
//! the emitted calls and the header's tables; `executed_crypto.rs` runs them against the host.

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

fn emitted(bytes: &[u8]) -> String {
    let mut code = bytes.to_vec();
    code.push(0xc3);
    let function = decode_function("crypto", &code, 0x7000, 0x7000 + code.len() as u64)
        .expect("decode instruction");
    emit_chunks(&[function], &EmitOptions::default())
        .expect("emit instruction")
        .remove(0)
        .c
}

#[test]
fn every_crypto_form_is_lowered_to_its_helper() {
    #[rustfmt::skip]
    let forms: &[(&[u8], &str)] = &[
        // aesenc xmm3,xmm2: state and destination xmm3, key xmm2, encrypt, not last
        (&[0x66, 0x0f, 0x38, 0xdc, 0xda], "lx_vec_aes(c,3,3,0,2,0,16,0,0,0);"),
        (&[0x66, 0x0f, 0x38, 0xdd, 0xda], "lx_vec_aes(c,3,3,0,2,0,16,0,1,0);"),
        (&[0x66, 0x0f, 0x38, 0xde, 0xda], "lx_vec_aes(c,3,3,0,2,0,16,1,0,0);"),
        (&[0x66, 0x0f, 0x38, 0xdf, 0xda], "lx_vec_aes(c,3,3,0,2,0,16,1,1,0);"),
        // vaesenc ymm3,ymm1,ymm2: both 128-bit lanes
        (&[0xc4, 0xe2, 0x75, 0xdc, 0xda], "lx_vec_aes(c,3,1,0,2,0,32,0,0,0);"),
        // vaesenclast xmm3,xmm1,xmm2: the upper half is zeroed
        (&[0xc4, 0xe2, 0x71, 0xdd, 0xda], "lx_vec_aes(c,3,1,0,2,0,16,0,1,1);"),
        // vaesdeclast ymm3,ymm1,[rsi+0x20]: a memory round key
        (&[0xc4, 0xe2, 0x75, 0xdf, 0x5e, 0x20], "lx_vec_aes(c,3,1,0,-1,"),
        (&[0x66, 0x0f, 0x38, 0xdb, 0xd9], "lx_vec_aesimc(c,3,1,0,0);"),
        // vaesimc xmm3,xmm1 (13 sites in GTA VI)
        (&[0xc4, 0xe2, 0x79, 0xdb, 0xd9], "lx_vec_aesimc(c,3,1,0,1);"),
        (&[0x66, 0x0f, 0x3a, 0xdf, 0xd9, 0x1b], "lx_vec_aeskeygen(c,3,1,0,27,0);"),
        (&[0x66, 0x0f, 0x3a, 0x44, 0xda, 0x10], "lx_vec_clmul(c,3,3,0,2,0,16,16,0);"),
        (&[0xc4, 0xe3, 0x75, 0x44, 0xda, 0x01], "lx_vec_clmul(c,3,1,0,2,0,32,1,0);"),
        (&[0x0f, 0x3a, 0xcc, 0xda, 0x02], "lx_vec_sha1rnds4(c,3,2,0,2);"),
        (&[0x0f, 0x38, 0xc8, 0xda], "lx_vec_sha1nexte(c,3,2,0);"),
        (&[0x0f, 0x38, 0xc9, 0xda], "lx_vec_sha1msg(c,3,2,0,0);"),
        (&[0x0f, 0x38, 0xca, 0xda], "lx_vec_sha1msg(c,3,2,0,1);"),
        (&[0x0f, 0x38, 0xcb, 0xda], "lx_vec_sha256rnds2(c,3,2,0);"),
        (&[0x0f, 0x38, 0xcc, 0xda], "lx_vec_sha256msg(c,3,2,0,0);"),
        (&[0x0f, 0x38, 0xcd, 0xda], "lx_vec_sha256msg(c,3,2,0,1);"),
    ];
    for (bytes, call) in forms {
        let c = emitted(bytes);
        assert!(c.contains(call), "{bytes:02x?}: expected {call} in\n{c}");
        assert!(
            !c.contains("lx_unsupported(c,0x7000ull"),
            "{bytes:02x?}\n{c}"
        );
    }
}

/// FIPS-197 figure 7: the S-box's corner and worked-example entries; the inverse table undoes it.
#[test]
fn the_header_carries_the_standard_s_box() {
    let header = runtime_header();
    let values = |name: &str| -> Vec<u8> {
        let start = header
            .find(&format!("{name}[256]={{"))
            .expect("table present");
        let body = &header[start..];
        let open = body.find('{').expect("open") + 1;
        let close = body.find('}').expect("close");
        body[open..close]
            .split(',')
            .filter_map(|value| value.trim().parse().ok())
            .collect()
    };
    let forward = values("LX_AES_SBOX");
    let backward = values("LX_AES_INV");
    assert_eq!(forward.len(), 256);
    assert_eq!(backward.len(), 256);
    for (input, output) in [(0x00, 0x63), (0x01, 0x7c), (0x53, 0xed), (0xff, 0x16)] {
        assert_eq!(forward[input], output, "S-box of {input:#x}");
    }
    for value in 0..256 {
        assert_eq!(backward[forward[value] as usize] as usize, value);
    }
    for helper in [
        "lx_vec_aes(",
        "lx_vec_aesimc(",
        "lx_vec_aeskeygen(",
        "lx_vec_clmul(",
        "lx_vec_sha1rnds4(",
        "lx_vec_sha256rnds2(",
    ] {
        assert!(header.contains(&format!("static inline void {helper}")));
    }
}
