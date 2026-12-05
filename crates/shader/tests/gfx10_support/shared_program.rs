//! A compute program that uses the group's shared memory every way GTA VI's programs do:
//! stores, loads of another lane's dword, updates with and without the word they find, two
//! addresses, bytes and halves, `addtid` from M0, 64-bit forms and `s_barrier`. Each thread
//! then stores twelve of its registers, one after another. `llvm-mc -mcpu=gfx1013` assembled
//! the words. Used by `shader gfx10_shared` and, on the device, `gpu gfx10_shared`.

use shader::gfx10::WaveSize;
use shader::{
    DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage, disassemble_gfx10,
};

use super::wave::Wave;

pub const GROUP: u32 = 64;
/// Four user words, group x, and LDS_SIZE 5: 2,560 bytes.
pub const RESOURCES: u32 = 5 << 15 | 0x88;
pub const SHARED_BYTES: usize = 5 * 512;
/// The registers each thread stores, in order.
pub const STORED: [u8; 12] = [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
pub const S_ENDPGM: u32 = 0xbf81_0000;

pub const BODY: [u32; 47] = [
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0x4a04_00ff, // v_add_nc_u32 v2, 0x1100, v0
    0x0000_1100,
    0x1606_00ff, // v_mul_u32_u24 v3, 0x1030507, v0
    0x0103_0507,
    0xd834_0100, // ds_write_b32 v1, v0 offset:256
    0x0000_0001,
    0xd834_0200, // ds_write_b32 v1, v3 offset:512
    0x0000_0301,
    0xd834_0000, // ds_write_b32 v1, v2
    0x0000_0201,
    0x4a06_0284, // v_add_nc_u32 v3, 4, v1
    0x3606_06ff, // v_and_b32 v3, 0xfc, v3
    0x0000_00fc,
    0xd8d8_0000, // ds_read_b32 v4, v3
    0x0400_0003,
    0xd800_0000, // ds_add_u32 v1, v0
    0x0000_0001,
    0xd8d8_0000, // ds_read_b32 v5, v1
    0x0500_0001,
    0xd8dc_4000, // ds_read2_b32 v[6:7], v1 offset1:64
    0x0600_0001,
    0xd8a0_0000, // ds_max_rtn_u32 v8, v1, v2
    0x0800_0201,
    0xd8b4_0000, // ds_wrxchg_rtn_b32 v9, v1, v0
    0x0900_0001,
    0xd878_0201, // ds_write_b8 v1, v2 offset:513
    0x0000_0201,
    0xda84_0202, // ds_write_b16_d16_hi v1, v2 offset:514
    0x0000_0201,
    0xd8e8_0201, // ds_read_u8 v10, v1 offset:513
    0x0a00_0001,
    0xd8ec_0202, // ds_read_i16 v11, v1 offset:514
    0x0b00_0001,
    0x7e18_02ff, // v_mov_b32 v12, 0x77778888
    0x7777_8888,
    0xda9c_0200, // ds_read_u16_d16_hi v12, v1 offset:512
    0x0c00_0001,
    0xbefc_03ff, // s_mov_b32 m0, 0x10800
    0x0001_0800,
    0xdac0_0004, // ds_write_addtid_b32 v2 offset:4
    0x0000_0200,
    0xdac4_0004, // ds_read_addtid_b32 v13 offset:4
    0x0d00_0000,
    0xd746_0010, // v_lshl_add_u32 v16, v0, 3, 0x400
    0x03fd_0700,
    0x0000_0400,
];

pub const TAIL: [u32; 5] = [
    0xd934_0000, // ds_write_b64 v16, v[2:3]
    0x0000_0210,
    0xbf8a_0000, // s_barrier
    0xd9d8_0000, // ds_read_b64 v[14:15], v16
    0x0e00_0010,
];

/// v17 = v0 * 48, where the thread's twelve dwords start.
pub const PLACE: [u32; 3] = [
    0x3422_0084, // v_lshlrev_b32 v17, 4, v0
    0xd746_0011, // v_lshl_add_u32 v17, v0, 5, v17
    0x0445_0b00,
];

/// `buffer_store_dword v<register>, v17, s[0:3], 0 offen offset:<4 * index>`.
pub fn store(index: usize, register: u8) -> [u32; 2] {
    [
        0xe070_1000 | (4 * index as u32),
        0x8000_0011 | u32::from(register) << 8,
    ]
}

pub fn words() -> Vec<u32> {
    let stores = STORED
        .iter()
        .enumerate()
        .flat_map(|(index, register)| store(index, *register));
    let words = BODY
        .iter()
        .chain(&TAIL)
        .chain(&PLACE)
        .copied()
        .chain(stores);
    words.chain([S_ENDPGM]).collect()
}

/// The stored dword of register `STORED[index]` in `lane`.
pub fn place(index: usize, lane: usize) -> usize {
    lane * STORED.len() + index
}

pub fn binary(resources: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [GROUP, 1, 1];
    let entry = DispatchEntry::of(Generation::Gfx10, resources);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words().iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// What the console stores: the 64-lane interpreter's buffer, by dword.
pub fn expected() -> Vec<u32> {
    let code: Vec<u8> = words().iter().flat_map(|word| word.to_le_bytes()).collect();
    let decoded = disassemble_gfx10(WaveSize::Wave64, &code).expect("decodes");
    let mut wave = Wave::new(&[0; 4]);
    wave.shared = vec![0; SHARED_BYTES];
    wave.run(&decoded);
    let dwords = STORED.len() * GROUP as usize;
    assert_eq!(wave.stored.len(), dwords);
    (0..dwords)
        .map(|index| wave.stored[&(4 * index as u32)])
        .collect()
}
