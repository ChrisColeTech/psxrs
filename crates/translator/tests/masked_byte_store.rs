#![allow(clippy::expect_used)]

use translator::{EmitOptions, decode_function, emit_chunks};

fn emitted(bytes: &[u8]) -> String {
    let mut code = bytes.to_vec();
    code.push(0xc3);
    let function = decode_function("masked", &code, 0x7000, 0x7000 + code.len() as u64)
        .expect("decode instruction");
    emit_chunks(&[function], &EmitOptions::default())
        .expect("emit instruction")
        .remove(0)
        .c
}

/// `maskmovdqu` (Gravity Rush 2's eboot uses the VEX form at 98 sites) stores, byte by byte at
/// `[rdi]`, the bytes of its first register whose mask byte in the second has the top bit set.
#[test]
fn maskmovdqu_stores_the_selected_bytes_at_rdi() {
    for bytes in [
        vec![0xc5, 0xf9, 0xf7, 0xca], // vmaskmovdqu xmm1,xmm2
        vec![0x66, 0x0f, 0xf7, 0xca], // maskmovdqu xmm1,xmm2
    ] {
        let c = emitted(&bytes);
        assert!(
            c.contains("lx_vec_get(c,1,0,16,s);lx_vec_get(c,2,0,16,m);"),
            "{c}"
        );
        assert!(c.contains("if(m[k]&0x80)lx_store(c,r7+k,1,s[k]);"), "{c}");
        assert!(!c.contains("lx_unsupported(c,0x7000ull"), "{c}");
    }
}

/// `rdtscp` (one site in Gravity Rush 2's eboot) reads the counter into edx:eax and the
/// processor id into ecx, each zero-extended. The counter and id come from `lx_tsc`/`lx_tsc_aux`
/// (the header's x86 builtins, or the runner elsewhere): `__rdtscp` is not declared by the headers
/// the runtime includes (the first Gravity Rush 2 build failed on it).
#[test]
fn rdtscp_writes_the_counter_and_the_processor_id() {
    let c = emitted(&[0x0f, 0x01, 0xf9]);
    assert!(
        c.contains("q=lx_tsc();r0=(uint32_t)q;r2=(uint32_t)(q>>32);r1=lx_tsc_aux();"),
        "{c}"
    );
    assert!(!c.contains("lx_unsupported(c,0x7000ull"), "{c}");
}
