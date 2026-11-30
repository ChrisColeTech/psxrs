#![allow(clippy::unwrap_used)]

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

fn emitted(bytes: &[u8]) -> String {
    let mut code = bytes.to_vec();
    code.push(0xc3);
    let function = decode_function("segment", &code, 0x7000, 0x7000 + code.len() as u64).unwrap();
    emit_chunks(&[function], &EmitOptions::default())
        .unwrap()
        .remove(0)
        .c
}

#[test]
fn getcontext_selector_stores_read_the_host_selector() {
    // mov [rdi+0xe8],cs ; mov [rdi+0x100],ss (Estival libc getcontext at 0x53d44)
    let cs = emitted(&[0x8c, 0x8f, 0xe8, 0, 0, 0]);
    assert!(
        cs.contains("lx_store(c,(r7 + 0xe8ull), 2,lx_segment_selector(1)"),
        "{cs}"
    );
    let ss = emitted(&[0x8c, 0x97, 0, 1, 0, 0]);
    assert!(ss.contains("lx_segment_selector(2)"), "{ss}");
    // mov eax,ds writes a register
    let ds = emitted(&[0x8c, 0xd8]);
    assert!(ds.contains("lx_segment_selector(3)"), "{ds}");
}

#[test]
fn segment_loads_and_fs_gs_reads_stay_named_traps() {
    for bytes in [&[0x8e, 0xd0][..], &[0x8c, 0xe0], &[0x8c, 0xe8]] {
        let c = emitted(bytes);
        assert!(
            c.contains("lx_unsupported(c,0x7000ull,4)"),
            "{bytes:02x?}: {c}"
        );
        assert!(!c.contains("lx_segment_selector("), "{bytes:02x?}: {c}");
    }
}

#[test]
fn the_runtime_header_defines_the_selector_reader() {
    assert!(runtime_header().contains("static inline uint64_t lx_segment_selector(int n)"));
}
