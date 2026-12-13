//! The lane path on the device (docs/waves/W1c.md): one GCN lane per invocation over guest
//! memory imported by address, against what GCN gives and against the wave model on the same
//! dispatch. The cross-lane reads of two waves of 64 (each wave's own subgroups); a load and
//! store bound in place on the imported piece, and copied where the V#'s base misses the
//! device's offset alignment, with GCN's zero past the V#'s range; atomics; a V# from a table.
//! The images are in `lane_path_images.rs`. Opt-in: `PSXRS_VULKAN=1`; run one at a time.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
#[path = "support/smrd_literal.rs"]
mod smrd_literal;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use gpu::LaneBound;
use lane_programs::{CROSS_GROUP, CROSS_LANE, LOAD_ADD, RESOURCES, binary, cross_lane_expected};
use wave_memory::{GUEST, Memory, POISON, enabled};
use wave_programs::buffer;

const INPUT: u64 = GUEST + 0x2000;

fn lane(binary: &shader::ShaderBinary, memory: &Memory) -> LaneBound {
    gpu::execute_lane(binary, [1, 1, 1], memory).unwrap_or_else(|error| panic!("{error:?}"))
}

fn wave(binary: &shader::ShaderBinary, resources: u32, memory: &Memory) {
    gpu::execute_wave(binary, resources, [1, 1, 1], memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
}

#[test]
fn the_cross_lane_reads_of_two_waves_match_gcn_and_the_wave_model() {
    if !enabled() {
        return;
    }
    let binary = binary(&CROSS_LANE, buffer(GUEST, 0x800), RESOURCES, CROSS_GROUP);
    let (lanes, waves) = (Memory::new(), Memory::new());
    lane(&binary, &lanes);
    wave(&binary, RESOURCES, &waves);
    let found = lanes.read(2 * 128);
    for x in 0..128 {
        let at = 2 * x as usize;
        assert_eq!(found[at..at + 2], cross_lane_expected(x), "thread {x}");
    }
    assert_eq!(found, waves.read(2 * 128));
}

/// The load-and-add over 64 input words `3 * x`, its input V# at `input` of `bytes`.
fn load_add(input: u64, bytes: u32) -> (Memory, Memory, LaneBound) {
    let mut user = buffer(GUEST, 0x100);
    user.extend(buffer(input, bytes));
    let binary = binary(&LOAD_ADD, user, RESOURCES, [64, 1, 1]);
    let mut memories = [Memory::new(), Memory::new()];
    for memory in &mut memories {
        for x in 0..64 {
            memory.put(input + u64::from(x) * 4, 3 * x);
        }
    }
    let [lanes, waves] = memories;
    let bound = lane(&binary, &lanes);
    wave(&binary, RESOURCES, &waves);
    assert_eq!(lanes.read(64), waves.read(64), "lane and wave");
    (lanes, waves, bound)
}

/// Both ranges fit in place. They are bound there on a device that shares the host's memory,
/// and on any device with `PSXRS_DIAG_LANE_IN_PLACE=1`; a card with memory of its own copies
/// ranges this small by choice (`wave_lane_copy_plan.rs`). Run with and without the variable
/// on such a card, both bindings are tested.
fn bound_as_the_device_binds(bound: &LaneBound) {
    let asked = std::env::var("PSXRS_DIAG_LANE_IN_PLACE").is_ok_and(|it| it == "1");
    let found = (bound.direct, bound.copied);
    match asked {
        true => assert_eq!(found, (2, 0)),
        false => assert!(matches!(found, (2, 0) | (0, 2)), "{found:?}"),
    }
}

#[test]
fn an_aligned_buffer_is_bound_in_place() {
    if !enabled() {
        return;
    }
    let (lanes, _, bound) = load_add(INPUT, 0x100);
    assert_eq!(lanes.read(64), (0..64).map(|x| 4 * x).collect::<Vec<_>>());
    bound_as_the_device_binds(&bound);
}

#[test]
fn a_buffer_off_the_devices_alignment_is_bound_aligned_down_in_place() {
    if !enabled() {
        return;
    }
    let (lanes, _, bound) = load_add(INPUT + 4, 0x100);
    assert_eq!(lanes.read(64), (0..64).map(|x| 4 * x).collect::<Vec<_>>());
    bound_as_the_device_binds(&bound);
}

/// A raw buffer load past the V#'s `num_records` returns 0 (Sea Islands ISA, 8.1.5), its
/// binding aligned or not.
#[test]
fn a_load_past_the_buffers_range_reads_zero() {
    if !enabled() {
        return;
    }
    for input in [INPUT, INPUT + 4, INPUT + 12] {
        let (lanes, _, _) = load_add(input, 0x80);
        let expected: Vec<_> = (0..64).map(|x| if x < 32 { 4 * x } else { x }).collect();
        assert_eq!(lanes.read(64), expected, "at {input:#x}");
        assert_eq!(lanes.read(65)[64], POISON);
    }
}

/// Four lanes' atomic adds land in place, aligned and aligned down, as in the wave model.
#[test]
fn atomic_adds_land_in_place_aligned_or_not() {
    if !enabled() {
        return;
    }
    for base in [INPUT, INPUT + 4] {
        let user = buffer(base, 0x30);
        let binary = binary(&lane_programs::ATOMIC_ADD, user, RESOURCES, [64, 1, 1]);
        let mut memories = [Memory::new(), Memory::new()];
        for memory in &mut memories {
            memory.put(base, 10);
            memory.put(base + 4, 20);
        }
        let [lanes, waves] = memories;
        let bound = lane(&binary, &lanes);
        wave(&binary, RESOURCES, &waves);
        let found = lanes.read_at(base, 2);
        // `glc` returns the old words 20-23 into v16, which the second add adds: 10 + 86.
        assert_eq!(found, [96, 24], "at {base:#x}, {bound:?}");
        assert_eq!(found, waves.read_at(base, 2));
    }
}

#[test]
fn smrd_literal_x4_reads_the_last_word() {
    if enabled() {
        smrd_literal::check();
    }
}

/// A scalar load through a V# read from a table in memory reads that V#'s word.
#[test]
fn a_scalar_load_through_a_table_reads_its_word() {
    if !enabled() {
        return;
    }
    let table = GUEST + 0x4000;
    let mut user = buffer(GUEST, 0x100);
    user.extend([0; 8]);
    user.extend([table as u32, (table >> 32) as u32]);
    let resources = lane_programs::TABLE_RESOURCES;
    let binary = binary(&lane_programs::TABLE_LOAD, user, resources, [64, 1, 1]);
    let mut memories = [Memory::new(), Memory::new()];
    for memory in &mut memories {
        for (i, word) in (0..).zip(buffer(INPUT, 0x100)) {
            memory.put(table + 4 * i, word);
        }
        memory.put(INPUT + 16, 1234);
    }
    let [lanes, waves] = memories;
    lane(&binary, &lanes);
    wave(&binary, resources, &waves);
    assert_eq!(waves.read(64), [1234; 64]);
    assert_eq!(lanes.read(64), [1234; 64]);
}

/// `buffer_load_format_x v4, v0, s[4:7], 0 idxen`; `v_lshlrev_b32 v3, 2, v0`;
/// `s_waitcnt vmcnt(0)`; `buffer_store_dword v4, v3, s[0:3], 0 offen`; `s_endpgm`.
const TAIL_LOAD: [u32; 7] = [
    0xe000_2000,
    0x8001_0400,
    0x3406_0082,
    0xbf8c_0f70,
    0xe070_1000,
    0x8000_0403,
    0xbf81_0000,
];

/// A structured buffer is bounded by its element index (First Light's `d7fe6238`): 63 16-bit
/// elements end two bytes into the dword of the last one, which both paths read. The lane
/// path bound the V#'s 126 bytes as 31 dwords and read the last element as 0.
#[test]
fn a_structured_buffers_last_element_is_read_whole() {
    if !enabled() {
        return;
    }
    let mut user = buffer(GUEST, 0x1000);
    let word3 = 0xfac | 4 << 12 | 2 << 15;
    user.extend([
        INPUT as u32,
        (INPUT >> 32) as u32 & 0xff | 2 << 16,
        63,
        word3,
    ]);
    let resources = wave_programs::PACKED_RESOURCES;
    let binary = binary(&TAIL_LOAD, user, resources, [64, 1, 1]);
    let mut memories = [Memory::new(), Memory::new()];
    for memory in &mut memories {
        for dword in 0..32 {
            memory.put(
                INPUT + 4 * dword,
                (0x100 + 2 * dword as u32 + 1) << 16 | (0x100 + 2 * dword as u32),
            );
        }
    }
    let [lanes, waves] = memories;
    let bound = lane(&binary, &lanes);
    wave(&binary, resources, &waves);
    let expected: Vec<u32> = (0..64)
        .map(|it| if it < 63 { 0x100 + it } else { 0 })
        .collect();
    assert_eq!(waves.read(64), expected, "the wave model");
    assert_eq!(lanes.read(64), expected, "the lane path: {bound:?}");
}

/// At a shared address the lane path keeps whichever active lane the device stored last, as
/// shadPS4 does (docs/waves/L1-GFX7.md §5, §6; was W2c's L-1, the last active lane in lane
/// order, which the wave model keeps): word 0 holds an odd lane, word 1 a lane below 40, and
/// the stores apart (`8 + 4 * lane`) each lane's own.
#[test]
fn a_same_address_store_keeps_one_active_lanes_word() {
    if !enabled() {
        return;
    }
    let user = buffer(GUEST, 0x1000);
    let resources = wave_programs::STORE_RESOURCES;
    let binary = binary(&wave_programs::SAME_ADDRESS, user, resources, [64, 1, 1]);
    let memory = Memory::new();
    let bound = lane(&binary, &memory);
    let expected = wave_programs::same_address_expected();
    let found = memory.read(expected.len());
    assert!(found[0] % 2 == 1 && found[0] < 64, "{found:?} {bound:?}");
    assert!(found[1] < 40, "{found:?} {bound:?}");
    assert_eq!(found[2..], expected[2..], "{bound:?}");
}
