//! Each lane stores s11, the last of four dwords starting at literal dword 257.
//! The sentinel is physically present even when the descriptor ends just before it.

use super::{GUEST, INPUT, Memory, POISON, RESOURCES, binary, buffer, lane, wave};
use std::io::Write;

const CODE: [u32; 8] = [
    0xc284_04ff, // s_buffer_load_dwordx4 s[8:11], s[4:7], literal
    257,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0x7e02_020b, // v_mov_b32 v1, s11
    0x3406_0082, // v_lshlrev_b32 v3, 2, v0
    0xe070_1000, // buffer_store_dword v1, v3, s[0:3], 0 offen
    0x8000_0103,
    0xbf81_0000, // s_endpgm
];

pub(super) fn check() {
    let pid = std::process::id();
    let _ = writeln!(std::io::stderr().lock(), "SMRD fixture PID {pid}");
    // Distinguish a byte offset or truncated literal from the intended address.
    let source: Vec<u32> = (0..262).map(|i| 0x5a00_0000 + i).collect();
    for (bytes, expected) in [(1044, 0x5a00_0104), (1040, 0)] {
        let mut user = buffer(GUEST, 256);
        user.extend(buffer(INPUT, bytes));
        let program = binary(&CODE, user, RESOURCES, [64, 1, 1]);
        for path in ["lane", "wave"] {
            let mut memory = Memory::new();
            for (index, &word) in (0..).zip(&source) {
                memory.put(INPUT + 4 * index, word);
            }
            if path == "lane" {
                lane(&program, &memory);
            } else {
                wave(&program, RESOURCES, &memory);
            }
            let out = memory.read(65);
            assert_eq!(out[..64], [expected; 64], "{path}, {bytes} bytes");
            assert_eq!(out[64], POISON, "{path} wrote past output");
            assert_eq!(memory.read_at(INPUT, source.len()), source, "{path} source");
            let _ = writeln!(
                std::io::stderr().lock(),
                "SMRD {pid} {path}: {bytes} bytes, 64 x {expected:#x}, guard and source intact"
            );
        }
    }
}
