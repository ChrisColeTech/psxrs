//! `v_readlane_b32` of a value that differs between lanes, as GTA VI's `60711e70` (a downsample
//! that sums rows with `v_permlanex16_b32` and reads lanes 0, 4, 32 and 36 of the sums): each
//! thread has v1 = 3 * thread + 1, reads four lanes of its wave into s8 to s11, and stores
//! them. The console gives every lane of a wave the same four words, those of the wave's own
//! lanes. `llvm-mc -mcpu=gfx1013` assembled the words. Used by `shader gfx10_readlane` and, on
//! the device, `gpu gfx10_readlane`.

use shader::gfx10::WaveSize;
use shader::{ShaderBinary, disassemble_gfx10};

use super::or_program;
use super::shared_program::{PLACE, S_ENDPGM, store};
use super::wave::{LANES, Wave};

/// The lanes read, in a wave of 64 and in a wave of 32.
pub const LANES_OF_64: [u32; 4] = [0, 5, 32, 37];
pub const LANES_OF_32: [u32; 4] = [0, 5, 31, 17];

/// `v_readlane_b32 s<register>, v1, <lane>`: lane as an inline constant.
fn read(register: u32, lane: u32) -> [u32; 2] {
    [
        0xd760_0000 | register,
        0x0200_0000 | (0x80 + lane) << 9 | 0x101,
    ]
}

pub fn words(lanes: [u32; 4]) -> Vec<u32> {
    let mut words = vec![
        0x1602_0083, // v_mul_u32_u24 v1, 3, v0
        0x4a02_0281, // v_add_nc_u32 v1, 1, v1
    ];
    for (index, lane) in lanes.into_iter().enumerate() {
        words.extend(read(8 + index as u32, lane));
    }
    words.extend([
        0x7e06_0208, // v_mov_b32 v3, s8
        0x7e08_0209, // v_mov_b32 v4, s9
        0x7e0a_020a, // v_mov_b32 v5, s10
        0x7e0c_020b, // v_mov_b32 v6, s11
    ]);
    words.extend(PLACE);
    for index in 0..4 {
        words.extend(store(index, 3 + index as u8));
    }
    words.push(S_ENDPGM);
    words
}

/// The program in one group of 64 threads, in waves of `wave`.
pub fn binary(wave: u32) -> ShaderBinary {
    let lanes = if wave == 64 { LANES_OF_64 } else { LANES_OF_32 };
    let mut binary = or_program::binary(64);
    binary.registers.wave_size = wave;
    binary.code = words(lanes).iter().flat_map(|w| w.to_le_bytes()).collect();
    binary
}

/// What the console stores: per thread, the four words, by the rule (the wave's lane
/// `lane` has 3 * its thread + 1).
pub fn expected(wave: usize) -> Vec<[u32; 4]> {
    let lanes = if wave == 64 { LANES_OF_64 } else { LANES_OF_32 };
    (0..LANES)
        .map(|thread| {
            let first = thread / wave * wave;
            lanes.map(|lane| 3 * (first as u32 + lane) + 1)
        })
        .collect()
}

/// What the 64-lane interpreter stores in a wave of 64.
pub fn interpreted() -> Vec<[u32; 4]> {
    let code: Vec<u8> = words(LANES_OF_64)
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    let decoded = disassemble_gfx10(WaveSize::Wave64, &code).expect("decodes");
    let mut wave = Wave::new(&[0; 4]);
    wave.run(&decoded);
    (0..LANES as u32)
        .map(|lane| [0, 4, 8, 12].map(|at| wave.stored[&(48 * lane + at)]))
        .collect()
}
