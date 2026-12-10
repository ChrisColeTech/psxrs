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
