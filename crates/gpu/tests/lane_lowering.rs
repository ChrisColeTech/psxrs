//! The lane path's lowerings of docs/16 §3's refusals on the device (docs/waves/W2c.md §2),
//! each against what GCN gives and against the wave model on the same dispatch. Opt-in:
//! `PSXRS_VULKAN=1`; run one at a time.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use lane_programs::binary;
use wave_memory::{GUEST, Memory, enabled};
use wave_programs::{
    LANE_SELECT, LOOP_RESOURCES, PACKED_LOAD, PACKED_RESOURCES, STORE_RESOURCES, UNEVEN_LOOP,
    buffer, lane_select_expected, typed_buffer, uneven_loop_expected,
};

/// The 16_16_16_16 SNORM_NZ input's dword `l`: a low and a high signed 16-bit field.
fn snorm_word(lane: u32) -> u32 {
    let low = (lane * 977 + 3) & 0xffff;
    let high = 0xffff_u32.wrapping_sub(lane * 1311) & 0xffff;
    high << 16 | low
}

/// GCN's SNORM_NZ (number format 6): `(2s + 1) / (2^16 - 1)`.
fn snorm_nz(field: u32) -> f32 {
    let signed = f64::from(field as u16 as i16);
    ((2.0 * signed + 1.0) / 65535.0) as f32
}

fn both(binary: &shader::ShaderBinary, resources: u32) -> (Memory, Memory) {
    let (mut lanes, mut waves) = (Memory::new(), Memory::new());
    for memory in [&mut lanes, &mut waves] {
        for lane in 0..65 {
            memory.put(GUEST + 0x1000 + u64::from(lane) * 4, snorm_word(lane));
        }
    }
    gpu::execute_lane(binary, [1, 1, 1], &lanes).unwrap_or_else(|error| panic!("{error:?}"));
    gpu::execute_wave(binary, resources, [1, 1, 1], &waves)
        .unwrap_or_else(|error| panic!("{error:?}"));
    (lanes, waves)
}

/// An uneven loop that reads the other half's LDS word each turn: the group turns it as often
/// as its longest lane, and each turn every lane still looping reads before any writes, as
/// the wave's lockstep does.
#[test]
fn an_uneven_loop_reading_the_other_half_matches_gcn_and_the_wave_model() {
    if !enabled() {
        return;
    }
    let binary = binary(
        &UNEVEN_LOOP,
        buffer(GUEST, 0x1000),
        LOOP_RESOURCES,
        [64, 1, 1],
    );
    let (lanes, waves) = both(&binary, LOOP_RESOURCES);
    assert_eq!(lanes.read(64), uneven_loop_expected());
    assert_eq!(lanes.read(64), waves.read(64));
}

/// The VOP2 `v_readlane_b32`/`v_writelane_b32`, whose lane select is a scalar source: lane 37
/// (the high half) read, lane 3 written. Both paths decode it the same (`formats/vector.rs`).
#[test]
fn vop2_lane_reads_and_writes_match_gcn_and_the_wave_model() {
    if !enabled() {
        return;
    }
    let binary = binary(
        &LANE_SELECT,
        buffer(GUEST, 0x1000),
        STORE_RESOURCES,
        [64, 1, 1],
    );
    let (lanes, waves) = both(&binary, STORE_RESOURCES);
    assert_eq!(waves.read(64), lane_select_expected(), "the wave model");
    assert_eq!(lanes.read(64), lane_select_expected(), "the lane path");
}

/// `s_load_dwordx4 s[4:7], s[0:1], 0`; `v_lshlrev_b32 v1, 8, v0`; `v_or_b32 v1, 0xab0007,
/// v1`; `s_waitcnt lgkmcnt(0)`; `buffer_store_format_x v1, v0, s[4:7], 0 idxen`; `s_endpgm`.
const NARROW_STORE: [u32; 8] = [
    0xc082_0100,
    0x3402_0088,
    0x3802_02ff,
    0x00ab_0007,
    0xbf8c_007f,
    0xe010_2000,
    0x8001_0100,
    0xbf81_0000,
];

/// First Light's `5b1e2375` (docs/waves/S1.md): a formatted store through a V# in a table, of
/// data format 16 UINT and stride 2, writes each lane's low 16 bits to its own two bytes, so
/// two lanes share a dword and the words past the 64 elements keep theirs. The lane path once
/// took the table V#'s format as 0 (raw dwords), leaving each dword one lane's word.
#[test]
fn a_sixteen_bit_store_through_a_table_writes_two_bytes_on_both_paths() {
    if !enabled() {
        return;
    }
    let table = GUEST + 0x800;
    let descriptor = [GUEST as u32, 2 << 16, 64, 4 | 4 << 12 | 2 << 15];
    let user = vec![table as u32, (table >> 32) as u32];
    let binary = binary(&NARROW_STORE, user, 2 << 1, [64, 1, 1]);
    let (mut lanes, mut waves) = (Memory::new(), Memory::new());
    for memory in [&mut lanes, &mut waves] {
        for (i, word) in (0..).zip(descriptor) {
            memory.put(table + 4 * i, word);
        }
    }
    gpu::execute_lane(&binary, [1, 1, 1], &lanes).unwrap_or_else(|error| panic!("{error:?}"));
    gpu::execute_wave(&binary, 2 << 1, [1, 1, 1], &waves)
        .unwrap_or_else(|error| panic!("{error:?}"));
    let element = |lane: u32| (lane << 8 | 7) & 0xffff;
    let mut expected: Vec<u32> = (0..32)
        .map(|i| element(2 * i + 1) << 16 | element(2 * i))
        .collect();
    expected.extend([wave_memory::POISON; 4]);
    assert_eq!(waves.read(36), expected, "the wave model");
    assert_eq!(lanes.read(36), expected, "the lane path");
}

/// `v_mov_b32 v1, 1`; `buffer_atomic_add v1, off, s[0:3], 0 glc`; `v_lshlrev_b32 v2, 2, v0`;
/// `s_waitcnt vmcnt(0)`; `buffer_store_dword v1, v2, s[0:3], 0 offen offset:256`; `s_endpgm`.
const WAVE_SLOTS: [u32; 8] = [
    0x7e02_0281,
    0xe0c8_4000,
    0x8000_0100,
    0x3404_0082,
    0xbf8c_0f70,
    0xe070_1100,
    0x8000_0102,
    0xbf81_0000,
];

/// D3 and W-7 (First Light's `df95c20b`, docs/waves/S1.md): a wave's appends take one
/// contiguous block from the counter, its lanes in lane order, whatever order the waves of
/// the group take theirs in. A group of four waves of 64 each add 1: each wave's slots are its
/// base plus its lane, and the bases are the four blocks. The lane path once added every
/// wave's low half before any high half, and the wave model added lane by lane, so a wave's
/// two halves took two blocks in the device's order. The lane path now adds each lane's own
/// atomic in the device's order, as shadPS4 does (docs/waves/L1-GFX7.md §5, §6): every lane
/// gets a slot of its own, the 256 slots are 0..256 in some order, and only the wave model's
/// are a block per wave.
#[test]
fn a_waves_appends_take_one_block_in_the_wave_model_and_own_slots_on_the_lane_path() {
    if !enabled() {
        return;
    }
    let binary = binary(
        &WAVE_SLOTS,
        buffer(GUEST, 0x1000),
        STORE_RESOURCES,
        [256, 1, 1],
    );
    let (mut lanes, mut waves) = (Memory::new(), Memory::new());
    lanes.put(GUEST, 0);
    waves.put(GUEST, 0);
    gpu::execute_lane(&binary, [1, 1, 1], &lanes).unwrap_or_else(|error| panic!("{error:?}"));
    gpu::execute_wave(&binary, STORE_RESOURCES, [1, 1, 1], &waves)
        .unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(lanes.read(1), vec![256], "the lane path: the counter");
    let mut slots = lanes.read_at(GUEST + 0x100, 256);
    slots.sort_unstable();
    assert_eq!(
        slots,
        (0..256).collect::<Vec<u32>>(),
        "the lane path: own slots"
    );
    for (memory, path) in [(&waves, "the wave model")] {
        assert_eq!(memory.read(1), vec![256], "{path}: the counter");
        let slots = memory.read_at(GUEST + 0x100, 256);
        let mut bases: Vec<u32> = slots.chunks(64).map(|wave| wave[0]).collect();
        for (wave, found) in slots.chunks(64).enumerate() {
            let expected: Vec<u32> = (0..64).map(|lane| found[0] + lane).collect();
            assert_eq!(found, expected, "{path}: wave {wave}'s slots");
        }
        bases.sort_unstable();
        assert_eq!(bases, vec![0, 64, 128, 192], "{path}: the waves' blocks");
    }
}

/// W-4: a 16_16_16_16 SNORM_NZ element (number format 6, First Light's `bdb8b51b`) reads
/// `(2s + 1) / (2^16 - 1)` per field on both paths, bit for bit alike; the wave model read
/// it as SNORM.
#[test]
fn a_snorm_nz_element_reads_gcns_fields_on_both_paths() {
    if !enabled() {
        return;
    }
    let mut user = buffer(GUEST, 0x1000);
    user.extend(typed_buffer(GUEST + 0x1000, 0x200, (12, 6)));
    let binary = binary(&PACKED_LOAD, user, PACKED_RESOURCES, [64, 1, 1]);
    let (lanes, waves) = both(&binary, PACKED_RESOURCES);
    assert_eq!(
        lanes.read(256),
        waves.read(256),
        "the lane path against the wave model"
    );
    for (lane, found) in (0..).zip(lanes.read(256).chunks(4)) {
        let (first, second) = (snorm_word(lane), snorm_word(lane + 1));
        let fields = [first, first >> 16, second, second >> 16].map(|it| it & 0xffff);
        for (channel, field) in fields.into_iter().enumerate() {
            let (is, want) = (f32::from_bits(found[channel]), snorm_nz(field));
            assert!(
                (is - want).abs() < 1e-6,
                "lane {lane} channel {channel}: {is}, not {want}"
            );
        }
    }
}

/// GCN's SNORM of a field of `bits` bits: `max(-1, s / (2^(bits-1) - 1))`.
fn snorm(field: u32, bits: u32) -> f32 {
    let signed = ((field << (32 - bits)) as i32) >> (32 - bits);
    (signed as f32 / ((1 << (bits - 1)) - 1) as f32).max(-1.0)
}

/// A 2_10_10_10 SNORM element (data format 9, number format 1, First Light's `929b8015`)
/// reads x, y and z from ten bits each from bit 0 and w from bits 30-31 on both paths, bit
/// for bit alike. The lane path refused it, and read data format 8 as two 8-bit channels.
#[test]
fn a_packed_ten_bit_snorm_element_reads_gcns_fields_on_both_paths() {
    if !enabled() {
        return;
    }
    let mut user = buffer(GUEST, 0x1000);
    user.extend(typed_buffer(GUEST + 0x1000, 0x200, (9, 1)));
    let binary = binary(&PACKED_LOAD, user, PACKED_RESOURCES, [64, 1, 1]);
    let (lanes, waves) = both(&binary, PACKED_RESOURCES);
    assert_eq!(
        lanes.read(256),
        waves.read(256),
        "the lane path against the wave model"
    );
    for (lane, found) in (0..).zip(lanes.read(256).chunks(4)) {
        let word = snorm_word(lane);
        let want = [(0, 10), (10, 10), (20, 10), (30, 2)]
            .map(|(bit, bits)| snorm((word >> bit) & ((1 << bits) - 1), bits));
        let is = [0, 1, 2, 3].map(|channel| f32::from_bits(found[channel]));
        for channel in 0..4 {
            let close = (is[channel] - want[channel]).abs() < 1e-6;
            assert!(close, "lane {lane} channel {channel}: {is:?}, not {want:?}");
        }
    }
}
