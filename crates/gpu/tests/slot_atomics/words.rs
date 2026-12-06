//! `gfx10_slot_atomics`'s program, and its buffers' words before and after it runs.

use super::dispatch;

pub const PROGRAM: [u32; 43] = [
    0x3404_0082, // v_lshlrev_b32 v2, 2, v0
    0x7e02_0281, // v_mov_b32 v1, 1
    0xe0c8_4010, // buffer_atomic_add v1, off, s[0:3], 0 offset:16 glc
    0x8000_0100,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x4a06_0214, // v_add_nc_u32 v3, s20, v1
    0x7e08_0300, // v_mov_b32 v4, v0
    0x7e0a_0301, // v_mov_b32 v5, v1
    0xe074_2000, // buffer_store_dwordx2 v[4:5], v3, s[4:7], 0 idxen
    0x8001_0403,
    0xe070_2008, // buffer_store_dword v0, v3, s[4:7], 0 idxen offset:8
    0x8001_0003,
    0xe030_1000, // buffer_load_dword v6, v2, s[12:15], 0 offen
    0x8003_0602,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x7e0e_02ff, // v_mov_b32 v7, 1000
    1000,
    0xe0f0_4004, // buffer_atomic_inc v7, off, s[8:11], 0 offset:4 glc
    0x8002_0700,
    0x7e10_02ff, // v_mov_b32 v8, 1000
    1000,
    0xe0f4_4008, // buffer_atomic_dec v8, off, s[8:11], 0 offset:8 glc
    0x8002_0800,
    0xe0fc_000c, // buffer_atomic_fmin v6, off, s[8:11], 0 offset:12
    0x8002_0600,
    0xe100_0014, // buffer_atomic_fmax v6, off, s[8:11], 0 offset:20
    0x8002_0600,
    0x4a12_00ff, // v_add_nc_u32 v9, 100, v0
    100,
    0x4a14_00ff, // v_add_nc_u32 v10, 0x5000, v0
    0x5000,
    0xe0c4_5100, // buffer_atomic_cmpswap v[9:10], v2, s[8:11], 0 offen offset:256 glc
    0x8002_0902,
    0x4a16_00ff, // v_add_nc_u32 v11, 200, v0
    200,
    0xe0c0_5200, // buffer_atomic_swap v11, v2, s[8:11], 0 offen offset:512 glc
    0x8002_0b02,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x7e14_030b, // v_mov_b32 v10, v11
    0x3418_0084, // v_lshlrev_b32 v12, 4, v0
    0xe078_1000, // buffer_store_dwordx4 v[7:10], v12, s[16:19], 0 offen
    0x8004_070c,
    0xbf81_0000, // s_endpgm
];
pub const THREADS: u32 = 64;
const COUNTER: u32 = 1000;
/// The slot is the number plus this: 2 for the first one.
pub const PLUS: u32 = 2_u32.wrapping_sub(COUNTER);
pub const STRIDE: u32 = 16;
pub const RECORDS: u32 = 60;
pub const POISON: u32 = 0xcccc_cccc;
const NAN: u32 = 0x7fc0_0000;

/// Each buffer's words before the dispatch, by its first user word.
pub fn initial(first: u8) -> Vec<u32> {
    let mut words = vec![POISON; (dispatch::BUFFER_BYTES / 4) as usize];
    match first {
        0 => words[4] = COUNTER,
        8 => {
            (words[1], words[2]) = (990, 30);
            (words[3], words[5]) = (5.0_f32.to_bits(), (-3.0_f32).to_bits());
            for t in 0..THREADS {
                let base = if t % 2 == 0 { 0x5000 } else { 0x7000 };
                words[64 + t as usize] = base + t;
                words[128 + t as usize] = 0x9000 + t;
            }
        }
        12 => {
            for (t, word) in (0..THREADS).zip(words.iter_mut()) {
                *word = match t {
                    7 => NAN,
                    _ => (t as f32 - 20.5).to_bits(),
                };
            }
        }
        _ => {}
    }
    words
}

/// The words each buffer should end as, by its first user word, from each thread's number.
pub fn expected(first: u8, numbers: &[u32]) -> Vec<u32> {
    let mut words = initial(first);
    match first {
        0 => words[4] = COUNTER + THREADS,
        4 => {
            for (t, number) in (0..THREADS).zip(numbers) {
                let slot = number.wrapping_add(PLUS);
                if slot < RECORDS {
                    let at = (slot * STRIDE / 4) as usize;
                    words[at..at + 3].copy_from_slice(&[t, *number, t]);
                }
            }
        }
        8 => {
            (words[1], words[2]) = (53, 967);
            (words[3], words[5]) = ((-20.5_f32).to_bits(), 42.5_f32.to_bits());
            for t in (0..THREADS).filter(|t| t % 2 == 0) {
                words[64 + t as usize] = t + 100;
            }
            for t in 0..THREADS {
                words[128 + t as usize] = t + 200;
            }
        }
        _ => {}
    }
    words
}
