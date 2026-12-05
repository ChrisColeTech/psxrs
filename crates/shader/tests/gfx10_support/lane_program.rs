//! A compute program that reads other lanes every way GTA VI's programs do: DPP16 with each
//! kind of pattern (`quad_perm`, `row_shr`, `row_ror`, `row_xmask`, `row_shl`, the mirrors,
//! `row_share`), with and without `bound_ctrl` and `fi`, row and bank masks,
//! `v_permlanex16_b32`/`v_permlane16_b32` and `ds_bpermute_b32`, all under an EXEC with lanes
//! off. Each thread then
//! stores twelve registers (`shared_program`'s stores). `llvm-mc -mcpu=gfx1013` assembled the
//! words. Used by `shader gfx10_cross_lane` and, on the device, `gpu gfx10_cross_lane`.

use shader::gfx10::WaveSize;
use shader::{
    DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage, disassemble_gfx10,
};

use super::shared_program::{PLACE, S_ENDPGM, store};
use super::wave::Wave;

/// Four user words, group x, no shared memory.
pub const RESOURCES: u32 = 0x88;
/// The registers each thread stores, in order.
pub const STORED: [u8; 12] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];

pub const BODY: [u32; 49] = [
    0x1602_00ff, // v_mul_u32_u24 v1, 0x1030507, v0
    0x0103_0507,
    0x4a02_02ff, // v_add_nc_u32 v1, 0x55, v1
    0x0000_0055,
    0x7e06_0300, // v_mov_b32 v3, v0
    0x7e08_0300, // v_mov_b32 v4, v0
    0x7e0a_0300, // v_mov_b32 v5, v0
    0x7e0c_0300, // v_mov_b32 v6, v0
    0x7e0e_0300, // v_mov_b32 v7, v0
    0x7e10_0300, // v_mov_b32 v8, v0
    0x7e12_0300, // v_mov_b32 v9, v0
    0x7e14_0300, // v_mov_b32 v10, v0
    0x7e16_0300, // v_mov_b32 v11, v0
    0x7e18_0300, // v_mov_b32 v12, v0
    0x7e1a_0300, // v_mov_b32 v13, v0
    0x7e1c_0300, // v_mov_b32 v14, v0
    0xbe94_03ff, // s_mov_b32 s20, 0x54761032
    0x5476_1032,
    0xbe95_03ff, // s_mov_b32 s21, 0xfedcba98
    0xfedc_ba98,
    0x161e_009c, // v_mul_u32_u24 v15, 28, v0
    0x3604_0085, // v_and_b32 v2, 5, v0
    0x7d8a_0480, // v_cmp_ne_u32 vcc, 0, v2
    0xbe8a_246a, // s_and_saveexec_b64 s[10:11], vcc
    0x7e06_02fa, // v_mov_b32_dpp v3, v1 quad_perm:[2,3,0,1] bound_ctrl:1
    0xff08_4e01,
    0x7e08_02fa, // v_mov_b32_dpp v4, v1 row_shr:3
    0xff01_1301,
    0x4a0a_0afa, // v_add_nc_u32_dpp v5, v1, v5 row_ror:8 bound_ctrl:1
    0xff09_2801,
    0x280c_0cfa, // v_max_u32_dpp v6, v1, v6 row_xmask:9
    0xff01_6901,
    0x260e_0efa, // v_min_u32_dpp v7, v1, v7 row_shl:2 bound_ctrl:1
    0xff09_0201,
    0x3810_10fa, // v_or_b32_dpp v8, v1, v8 row_mirror
    0xff01_4001,
    0x7e12_02fa, // v_mov_b32_dpp v9, v1 row_half_mirror bound_ctrl:1
    0xff09_4101,
    0x7e14_02fa, // v_mov_b32_dpp v10, v1 row_share:5 bound_ctrl:1 fi:1
    0xff0d_5501,
    0x7e16_02fa, // v_mov_b32_dpp v11, v1 row_shr:1 row_mask:0x5 bank_mask:0xa
    0x5a01_1101,
    0xdacc_000c, // ds_bpermute_b32 v12, v15, v1 offset:12
    0x0c00_010f,
    0xd778_100d, // v_permlanex16_b32 v13, v1, s20, s21 op_sel:[0,1]
    0x0054_2901,
    0xd777_000e, // v_permlane16_b32 v14, v1, s20, s21
    0x0054_2901,
    0xbefe_04c1, // s_mov_b64 exec, -1
];

pub fn words() -> Vec<u32> {
    let stores = STORED
        .iter()
        .enumerate()
        .flat_map(|(index, register)| store(index, *register));
    let words = BODY.iter().chain(&PLACE).copied().chain(stores);
    words.chain([S_ENDPGM]).collect()
}

/// The program in a group of `threads` along x.
pub fn binary(threads: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [threads, 1, 1];
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words().iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// What the console stores for one wave of 64: the 64-lane interpreter's buffer, by dword.
pub fn expected() -> Vec<u32> {
    let code: Vec<u8> = words().iter().flat_map(|word| word.to_le_bytes()).collect();
    let decoded = disassemble_gfx10(WaveSize::Wave64, &code).expect("decodes");
    let mut wave = Wave::new(&[0; 4]);
    wave.run(&decoded);
    let dwords = STORED.len() * 64;
    assert_eq!(wave.stored.len(), dwords);
    (0..dwords)
        .map(|index| wave.stored[&(4 * index as u32)])
        .collect()
}
