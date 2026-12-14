//! CPU-only reach checks against real gfx7 lane modules.

use shader::{BoundMemory, Generation, MemoryRange, ShaderBinary};

use super::reach::known_dwords;
use super::{Compiled, LaneFor, LaneState, compile};

#[allow(dead_code)]
#[path = "../../../../../../shader/tests/support/cut_programs.rs"]
mod cut_programs;
#[allow(dead_code)]
#[path = "../../../../../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
mod timing;

const GROUP: [u32; 3] = [64, 1, 1];

fn buffer(address: u32) -> [u32; 4] {
    [address, 0, 4096, 0x0002_4fac]
}

/// Sum constant dwords from one or two V#s and store the result per thread.
/// Each new load of a given binding extends its reach.
fn loads(count: u32) -> ShaderBinary {
    let user = [buffer(0x1000), buffer(0x2000), buffer(0x3000)].concat();
    let mut words = vec![0x7e02_0280]; // v_mov_b32 v1, 0
    for i in 0..count {
        words.extend([
            0xe030_0008 + 4 * i, // buffer_load_dword v3, off, offset:8+4*i
            0x8000_0300 | ((i % 2) << 16),
            0xbf8c_0f70, // s_waitcnt vmcnt(0)
            0x4a02_0303, // v_add_i32 v1, vcc, v3, v1
        ]);
    }
    words.extend([
        0x3404_0082, // v_lshlrev_b32 v2, 2, v0
        0xe070_1000, // buffer_store_dword v1, v2, s[8:11], 0 offen
        0x8002_0102,
        0xbf81_0000,
    ]);
    lane_programs::binary(&words, user, 12 << 1, GROUP)
}

fn pair(binary: &ShaderBinary, variant: LaneFor) -> (Compiled, Compiled) {
    let numbered = ((7, GROUP, 0), variant);
    let scan = compile(&numbered, binary, false, false).expect("scan");
    let cached = compile(&numbered, binary, false, true).expect("cached");
    assert_eq!(scan.key, cached.key);
    assert_eq!(
        scan.module.words_to_validate(),
        cached.module.words_to_validate()
    );
    assert!(scan.reach.is_none());
    let expected = scan.module.constant_reach();
    assert_eq!(cached.reach.as_deref(), Some(expected.as_slice()));
    (scan, cached)
}

fn bound(binding: u32, bytes: u64) -> BoundMemory {
    BoundMemory {
        binding,
        range: MemoryRange { address: 0, bytes },
    }
}

fn lengths(entry: &Compiled, bindings: &[BoundMemory]) -> Vec<(u32, u32)> {
    known_dwords(&entry.module, entry.reach.as_deref(), bindings)
}

#[test]
fn lane_reach_keeps_sorted_maxima_and_uses_first_current_binding() {
    let (scan, cached) = pair(&loads(4), LaneFor::default());
    let reach = scan.module.constant_reach();
    assert_eq!(reach.len(), 2);
    let (a, end_a) = reach[0];
    let (b, end_b) = reach[1];
    assert!(a < b);
    assert_eq!((end_a, end_b), (5, 6));
    for entry in [&scan, &cached] {
        assert!(lengths(entry, &[]).is_empty());
        assert_eq!(lengths(entry, &[bound(b, 12)]), [(b, 3)]);
        for (bytes, expect) in [
            (0, 0),
            (3, 0),
            (4, 1),
            (19, 4),
            (20, 5),
            (21, 5),
            (1 << 34, 5),
            (u64::MAX, 5),
            (7, 1),
        ] {
            let memory = [bound(b, 23), bound(a, bytes), bound(a, 40), bound(b, 24)];
            assert_eq!(lengths(entry, &memory), [(a, expect), (b, 5)]);
        }
    }
}

#[test]
fn lane_reach_is_local_even_for_identical_pipeline_numbers_and_empty_cuts() {
    let (_, one) = pair(&loads(1), LaneFor::default());
    let (_, many) = pair(&loads(32), LaneFor::default());
    let binary = cut_programs::cut_program(buffer(0x4000).to_vec());
    let (scan, empty) = pair(&binary, LaneFor::default());
    assert_eq!((one.key, many.key), (empty.key, empty.key));
    let binding = one.module.constant_reach()[0].0;
    let full = [bound(binding, u64::MAX)];
    assert_eq!(lengths(&one, &full), [(binding, 3)]);
    assert_eq!(lengths(&many, &full), [(binding, 33)]);
    assert_eq!(empty.reach.as_deref(), Some([].as_slice()));
    assert!(lengths(&empty, &full).is_empty());
    let a = scan.module.cut().expect("cut");
    let b = empty.module.cut().expect("cut");
    assert_eq!((&a.first, &a.second), (&b.first, &b.second));
    assert_eq!(lengths(&one, &full), [(binding, 3)]);
}

#[test]
fn lane_reach_respecializes_after_shrink_then_reuses_the_proven_variant() {
    let binary = loads(1);
    let mut user = binary.registers.user_sgprs.clone();
    let mut lane = LaneState::default();
    let mut wanted = LaneFor::default().unassumed();
    let mut keys = Vec::new();
    for (bytes, expected) in [(12, 3), (13, 3), (11, 2), (0, 0), (4096, 3)] {
        user[2] = bytes;
        for _ in 0..2 {
            let numbered = ((9, GROUP, 0), wanted.clone());
            let entry = lane.modules.entry(numbered.clone());
            let result = entry.or_insert_with(|| compile(&numbered, &binary, false, true));
            let entry = result.as_ref().expect("compiled variant");
            let module = &entry.module;
            let bindings = module.buffer_memory(&user, &mut |_| None).expect("V#s");
            let next = lengths(entry, &bindings);
            assert_eq!(next, known_dwords(module, None, &bindings));
            assert_eq!(next, [(module.constant_reach()[0].0, expected)]);
            if next == wanted.lengths {
                let scan = compile(&numbered, &binary, false, false).expect("scan");
                let words = module.words_to_validate();
                assert_eq!(words, scan.module.words_to_validate());
                let branches = words
                    .iter()
                    .filter(|w| **w & 0xffff == 250 && **w >> 16 >= 4);
                keys.push((entry.key, branches.count()));
                break;
            }
            wanted.lengths = next;
        }
    }
    assert_eq!(lane.modules.len(), 4);
    assert_eq!(keys.len(), 5);
    assert_eq!(keys[0], keys[1]);
    assert_eq!(keys[0], keys[4]);
    assert_ne!(keys[2].0, keys[3].0);
    assert_eq!(keys[2].1, keys[0].1 + 1);
    assert_eq!(keys[3].1, keys[2].1);
}

#[test]
fn lane_reach_preserves_compile_refusal_and_descriptor_failure() {
    let mut binary = loads(2);
    let (scan, cached) = pair(&binary, LaneFor::default());
    let bad = |e: &Compiled| {
        e.module
            .buffer_memory(&[], &mut |_| None)
            .expect_err("short")
    };
    assert_eq!(bad(&scan).to_string(), bad(&cached).to_string());
    binary.generation = Generation::Gfx10;
    let refusal = |cache| {
        compile(&((7, GROUP, 0), LaneFor::default()), &binary, false, cache)
            .err()
            .expect("gfx10 refused")
    };
    assert_eq!(refusal(false), refusal(true));
}

#[test]
fn lane_reach_rereads_the_table_and_stops_at_the_first_missing_word() {
    use lane_programs::{TABLE_LOAD, TABLE_RESOURCES, binary};

    let mut user = buffer(0x1000).to_vec();
    user.resize(14, 0);
    user[12] = 0x8000;
    let program = binary(&TABLE_LOAD, user.clone(), TABLE_RESOURCES, GROUP);
    let (scan, cached) = pair(&program, LaneFor::default());
    let reach = scan.module.constant_reach();
    assert_eq!(reach.len(), 1);
    let (binding, end) = reach[0];
    assert_eq!(end, 5);
    for entry in [&scan, &cached] {
        for bytes in [Some(20), Some(19), None, Some(32)] {
            let mut reads = Vec::new();
            let mut read = |address| {
                reads.push(address);
                match address {
                    0x8000 => Some(0x2000),
                    0x8004 if bytes.is_some() => Some(0),
                    0x8008 => bytes,
                    _ => None,
                }
            };
            let memory = entry.module.buffer_memory(&user, &mut read);
            if let Some(bytes) = bytes {
                assert_eq!(reads, [0x8000, 0x8004, 0x8008]);
                let found = lengths(entry, &memory.expect("table"));
                assert_eq!(found, [(binding, (bytes / 4).min(5))]);
            } else {
                assert!(memory.is_err());
                assert_eq!(reads, [0x8000, 0x8004]);
            }
        }
    }
}
