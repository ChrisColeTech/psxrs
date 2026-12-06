#![allow(clippy::expect_used)]

//! AGC's memory packets word by word (acquire, release, events, data writes, waits), and the
//! patches of packets already in a buffer.

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{BUFFER, PACKETS, agc};

const ACQUIRE: &str = "57labkp+rSQ";
const RELEASE: &str = "wr23dPKyWc0";
const EVENT: &str = "aJf+j5yntiU";
const WRITE: &str = "i1jyy49AjXU";
const WAIT: &str = "VmW0Tdpy420";
const INVALID_PACKET: u64 = 0x8a6c_000c;
const LABEL: u64 = 0x12_3456_7890;

#[test]
fn an_acquire_covers_its_blocks() {
    let agc = agc(0x100, 0);
    let acquire = |arguments: [u64; 6], words: [u32; 7]| {
        let mut all = vec![0xc006_5800];
        all.extend(words);
        agc.builds(ACQUIRE, &arguments, &all);
    };
    // 0x101 bytes from 0x80 into a block are two blocks; invalidating the second-level cache
    // (bit 14) also writes it back (bit 15); the poll is in units of 16 cycles.
    acquire(
        [1, 0x0200_0040, 0x4001, 0xab_1234_5680, 0x101, 0x123],
        [0x8200_0040, 2, 0, 0xab12_3456, 0, 0x12, 0xc001],
    );
    // All of memory, and the most the poll can be.
    let all = u64::MAX;
    acquire(
        [0, 0, 0x8_0000 | 0x300, 0, all, 0xffff_ffff],
        [0, 0xffff_ffff, 0xff, 0, 0, 0xffff, 0x300],
    );
    acquire([0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0, 0]);
    // Tetris Forever's first one: bit 14 of the operations, over everything from block 1.
    acquire(
        [0, 0x200_7fc0, 0, 0x100, all, 0],
        [0x200_7fc0, 0xffff_fffe, 0xff, 1, 0, 0, 0],
    );
    agc.refuses(
        ACQUIRE,
        &[0, 1 << 14, 0, 0x200, all, 0],
        "operations 0x4000",
    );
    // GTA VI's depth flush (bit 26) covers everything from block 1, as bit 14 does; a ranged
    // first-level invalidate (bit 1) becomes a whole one, and bit 12 takes itself away.
    acquire(
        [1, 1 << 26, 0x1002, 0xfb_f86f_0000, 0xaf_0000, 0],
        [0x8400_4000, 0xffff_fffe, 0xff, 1, 0, 0, 1],
    );
    agc.refuses(ACQUIRE, &[0, 1 << 14, 0, 0, 0, 0], "operations 0x4000");
    // GTA VI's story load: bit 14 over all memory from address 0 is the same packet as from
    // block 1 (AnyPS5's words; rps5e covers all memory too).
    acquire(
        [1, 1 << 14, 0, 0, all, 0],
        [0x8000_4000, 0xffff_fffe, 0xff, 1, 0, 0, 0],
    );
    agc.refuses(ACQUIRE, &[2, 0, 0, 0, 0, 0], "engine 2");
    agc.refuses(ACQUIRE, &[0, 0, 0, 0x1000, all, 0], "bytes at 0x1000");
}

/// Action, cache, destination, policy, address, kind, data, GDS offset and size, interrupt,
/// context.
#[test]
fn a_release_is_the_hardwares_own_packet() {
    let agc = agc(0x100, 0);
    let data = 0x1122_3344_5566_7788;
    // A 64-bit write with an interrupt; invalidating without writing back does both.
    agc.builds(
        RELEASE,
        &[0x28, 0x110, 1, 3, LABEL, 2, data, 0, 0, 2, 0x55],
        &[
            0xc006_4900,
            0x28 | 5 << 8 | 0x310 << 12 | 3 << 25,
            1 << 16 | 2 << 24 | 2 << 29,
            0x3456_7890,
            0x12,
            0x5566_7788,
            0x1122_3344,
            0x55,
        ],
    );
    // An end-of-shader action (event index 6), GDS data, and an interrupt alone.
    agc.builds(
        RELEASE,
        &[0x2f, 0, 0, 0, LABEL + 4, 5, 0, 0x10, 0x20, 0, 0],
        &[
            0xc006_4900,
            0x62f,
            5 << 29,
            0x3456_7894,
            0x12,
            0x20_0010,
            0,
            0,
        ],
    );
    agc.builds(
        RELEASE,
        &[0x14, 0, 0, 0, 0, 0, 0, 0, 0, 4, 9],
        &[0xc006_4900, 0x514, 4 << 24, 0, 0, 0, 0, 9],
    );
    let refused: [([u64; 11], &str); 8] = [
        ([0x40, 0, 0, 0, LABEL, 1, 0, 0, 0, 0, 0], "action 0x40"),
        ([0x28, 0, 2, 0, LABEL, 1, 0, 0, 0, 0, 0], "destination 2"),
        ([0x28, 0, 0, 0, LABEL, 4, 0, 0, 0, 0, 0], "kind 4"),
        ([0x28, 0, 0, 0, LABEL, 1, data, 0, 0, 0, 0], "kind 1"),
        ([0x28, 0, 0, 0, LABEL + 4, 2, 0, 0, 0, 0, 0], "kind 2"),
        ([0x28, 0, 0, 0, LABEL, 1, 0, 1, 0, 0, 0], "at 0x1,"),
        ([0x28, 0, 0, 0, LABEL, 1, 0, 0, 0, 5, 0], "interrupt 5"),
        ([0x28, 0, 0, 0, LABEL, 0, 0, 0, 0, 4, 0], "interrupt 4"),
    ];
    for (arguments, named) in refused {
        agc.refuses(RELEASE, &arguments, named);
    }
}

#[test]
fn events_have_their_index_and_two_have_an_address() {
    let agc = agc(0x100, 0);
    for event in [7, 15, 16] {
        agc.builds(EVENT, &[event, 0], &[0xc000_4600, 0x400 | event as u32]);
    }
    agc.builds(EVENT, &[0x2c, LABEL], &[0xc000_4600, 0x2c]);
    for event in [0x38, 0x39] {
        let words = [0xc002_4600, 0x100 | event as u32, 0x3456_7890, 0x12];
        agc.builds(EVENT, &[event, LABEL], &words);
        agc.refuses(EVENT, &[event, LABEL + 4], "event");
        agc.refuses(EVENT, &[event, 0], "event");
    }
    agc.refuses(EVENT, &[0x40, 0], "event 0x40");
}

#[test]
fn data_is_copied_into_a_write() {
    let agc = agc(0x100, 0);
    let data = PACKETS + 0x300;
    agc.put(data, &[7, 8]);
    let control = 1 << 30 | 2 << 8 | 1 << 16 | 1 << 20 | 3 << 25;
    let words = [0xc004_3700, control, 0x3456_7890, 0x12, 7, 8];
    let at = agc.builds(WRITE, &[5, 3, LABEL, data, 2, 1, 1], &words);
    agc.refuses(WRITE, &[0, 0, LABEL, data, 1, 0, 1], "confirm 1");
    agc.refuses(WRITE, &[32, 0, LABEL, data, 1, 0, 0], "destination 32");
    agc.refuses(WRITE, &[5, 0, LABEL + 1, data, 1, 0, 0], "to 0x1234567891");
    agc.refuses(WRITE, &[5, 0, LABEL, 0, 1, 0, 0], "from 0x0");
    agc.refuses(WRITE, &[5, 0, LABEL, data, 0, 0, 0], "0 words");
    const PATCH: &str = "fPSCdQxgpSw";
    assert_eq!(agc.call(PATCH, &[at, 0x77_0000_0100]), Ok(0));
    assert_eq!(agc.words(at + 4, 4), [control, 0x100, 0x77, 7]);
    assert!(agc.call(PATCH, &[at, 0x101]).is_err());
    let other = agc.builds(EVENT, &[7, 0], &[0xc000_4600, 0x407]);
    assert_eq!(agc.call(PATCH, &[other, 0x100]), Ok(INVALID_PACKET));
}

/// Size, comparison, operation, policy, address, reference, mask, poll cycles.
#[test]
fn a_wait_is_between_two_notes() {
    const PATCH: &str = "3KDcnM3lrcU";
    let agc = agc(0x100, 0);
    let (reference, mask) = (0x1_0000_0002, 0x3_0000_0004);
    let narrow = [
        [0xc002_7904, 0x342, 0xc801_0012, 0x3456_7890].as_slice(),
        &[0xc005_3c00, 0x10 | 3 | 1 << 8 | 4 << 4 | 2 << 25],
        &[0x3456_7890, 0x12, 2, 4, 0x10],
        &[0xc001_7904, 0x342, 0xc800_0000],
    ]
    .concat();
    let arguments = [0, 3, 5, 2, LABEL, reference, mask, 0x100];
    let at = agc.builds(WAIT, &arguments, &narrow);
    let wide = [
        [0xc002_7904, 0x342, 0xc802_0012, 0x3456_7890].as_slice(),
        &[0xc007_9300, 0x10 | 3 | 1 << 8 | 4 << 5],
        &[0x3456_7890, 0x12, 2, 1, 4, 3, 0],
        &[0xc001_7904, 0x342, 0xc800_0000],
    ]
    .concat();
    let arguments = [1, 3, 5, 0, LABEL, reference, mask, 0];
    let at_wide = agc.builds(WAIT, &arguments, &wide);
    assert_eq!(agc.call(WAIT, &[BUFFER, 2, 0, 0, 0, LABEL]), Ok(0));
    agc.refuses(WAIT, &[0, 7, 0, 0, LABEL, 0, 0, 0], "comparison 7");
    agc.refuses(WAIT, &[1, 3, 8, 0, LABEL, 0, 0, 0], "operation 8");
    agc.refuses(WAIT, &[0, 3, 0, 0, LABEL + 2, 0, 0, 0], "address");
    agc.refuses(WAIT, &[0, 3, 0, 0, 1 << 48, 0, 0, 0], "address");
    agc.refuses(WAIT, &[0, 3, 0, 0, LABEL, 0, 0, 0x10_0000], "poll 0x10000");
    // Both copies of the address change, and nothing else.
    for (at, before) in [(at, &narrow), (at_wide, &wide)] {
        assert_eq!(agc.call(PATCH, &[at, 0x77_0000_0100]), Ok(0));
        let mut after = before.clone();
        after[2] = after[2] & 0xffff_0000 | 0x77;
        after[3] = 0x100;
        after[6] = 0x100;
        after[7] = 0x77;
        assert_eq!(agc.words(at, after.len()), after);
        assert!(agc.call(PATCH, &[at, 0x102]).is_err());
        assert_eq!(agc.words(at, after.len()), after);
        let inside = agc.call(PATCH, &[at + 16, 0x100]);
        assert_eq!(inside, Ok(INVALID_PACKET), "not the first note");
    }
}

#[test]
fn a_releases_address_and_a_packets_data() {
    const PATCH: &str = "0fWWK5uG9rQ";
    const DATA: &str = "V++UgBtQhn0";
    let agc = agc(0x100, 0);
    let release = [0x28, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0];
    let at = agc.position();
    let mut arguments = vec![BUFFER];
    arguments.extend(release);
    assert_eq!(agc.call(RELEASE, &arguments), Ok(at));
    assert_eq!(agc.call(PATCH, &[at, 0x77_0000_0108]), Ok(0));
    assert_eq!(agc.words(at + 12, 3), [0x108, 0x77, 0]);
    assert!(agc.call(PATCH, &[at, 0x104]).is_err(), "64-bit data");
    let event = agc.builds(EVENT, &[7, 0], &[0xc000_4600, 0x407]);
    assert_eq!(agc.call(PATCH, &[event, 0x100]), Ok(INVALID_PACKET));
    let nop = agc.builds("LtTouSCZjHM", &[2], &[0xc000_1000, 0]);
    let short = agc.builds("LtTouSCZjHM", &[1], &[0xffff_1000]);
    let out = PACKETS + 0x300;
    for (packet, kind, data) in [
        (nop, 0, nop + 4),
        (nop, 1, nop + 8),
        (short, 0, 0),
        (short, 1, short + 8),
    ] {
        agc.put_wide(out, u64::MAX);
        assert_eq!(agc.call(DATA, &[out, packet, kind]), Ok(0));
        let found = agc.words(out, 2);
        assert_eq!(found, [data as u32, (data >> 32) as u32]);
    }
    assert_eq!(agc.call(DATA, &[0, nop, 0]), Ok(0x8002_0016));
    assert_eq!(agc.call(DATA, &[out, 0, 0]), Ok(0x8002_0016));
}
