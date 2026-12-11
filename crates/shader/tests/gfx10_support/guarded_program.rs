//! A compute program whose addresses no thread number and dispatch word makes: thread `t`
//! loads the dword at byte `4t ^ x` of the V# in s[4:7] (`x` is user word 8), and stores it at
//! byte `4t ^ x ^ 64` of the V# in s[0:3]. The module checks both against their V#s' range
//! rules itself (`translate/gfx10/guest/inline_range.rs`); the loaded V# is never stored to and
//! the stored one never loaded, and no two threads store to one dword. Words assembled by hand
//! from `data/gfx10_opcodes.tsv` and the encodings `loaded_program.rs` shows. Used by `shader
//! gfx10_guarded_access` and, on the device, `gpu gfx10_guarded_access`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::loaded_program::{GROUP, RESOURCES, WAVE};
use super::shared_program::S_ENDPGM;

pub const WORDS: [u32; 9] = [
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0x3a04_0208, // v_xor_b32 v2, s8, v1
    // buffer_load_dword v3, v2, s[4:7], 0 offen
    0xe030_1000,
    0x8001_0302,
    0x3a08_04c0, // v_xor_b32 v4, 64, v2
    0xbf8c_0070, // s_waitcnt vmcnt(0) lgkmcnt(0)
    // buffer_store_dword v3, v4, s[0:3], 0 offen
    0xe070_1000,
    0x8000_0304,
    S_ENDPGM,
];

pub fn binary(user_words: [u32; 9]) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user_words.to_vec());
    registers.workgroup_size = [GROUP, 1, 1];
    registers.wave_size = WAVE;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: WORDS.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The V# rule of a dword at byte `at` with no index and no scalar offset, and the V#'s memory
/// holding it: whether the module loads or stores it.
pub fn inside(descriptor: [u32; 4], at: u32) -> bool {
    let [_, high, records, control] = descriptor;
    let (stride, select) = (high >> 16 & 0x3fff, control >> 28 & 3);
    let fits = |size: u64| size >= 4 && u64::from(at) <= size - 4;
    let rule = match select {
        0 => 0 < records && fits(u64::from(stride)),
        1 => 0 < records,
        2 => records != 0,
        _ => fits(u64::from(records)),
    };
    let unit = if select == 3 {
        1
    } else {
        u64::from(stride.max(1))
    };
    rule && fits(u64::from(records) * unit)
}
