#![allow(clippy::expect_used)]

//! Kept streams let go of ranges before the cache is full: a new range's stale overlaps, the
//! ranges no draw used for `STREAM_KEPT_SENDS` sends; and the cache counts the words worked out
//! from kept bytes.

use os::watch::Stamp;

use super::KeptStreams;
use crate::constants::STREAM_KEPT_SENDS;
use crate::model::descriptors::BufferView;
use crate::services::renderer::attributes::integers;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::StreamBytes;

const STAMP: Stamp = Stamp {
    epoch: 1,
    layout: 0,
};

fn keep(kept: &mut KeptStreams, at: (u64, u64)) {
    kept.keep(at, &vec![at.0 as u8; at.1 as usize], false, STAMP);
}

/// Draws in different sends that read overlapping slices of one buffer don't push each other
/// out: each is kept and found again. A ring's old places go when they age out.
#[test]
fn overlapping_ranges_of_different_sends_stay_until_they_age_out() {
    let mut kept = KeptStreams::default();
    let (first, second) = ((0x1000, 64), (0x1020, 64));
    keep(&mut kept, first);
    kept.sent();
    keep(&mut kept, second);
    kept.sent();
    assert!(
        kept.since(first).is_some(),
        "an earlier send's overlap stays"
    );
    assert!(kept.since(second).is_some());
    for _ in 0..2 * STREAM_KEPT_SENDS {
        assert!(kept.share(second, STAMP).is_some());
        kept.sent();
    }
    assert!(kept.since(first).is_none(), "unused for a whole period");
    assert_eq!(kept.bytes(), 64);
}

/// Two ranges of one buffer that this send's draws both use don't push each other out.
#[test]
fn overlapping_ranges_used_in_the_same_send_both_stay() {
    let mut kept = KeptStreams::default();
    keep(&mut kept, (0x1000, 64));
    keep(&mut kept, (0x1020, 64));
    assert!(kept.since((0x1000, 64)).is_some());
    assert!(kept.since((0x1020, 64)).is_some());
    assert_eq!(kept.bytes(), 128);
}

#[test]
fn ranges_no_draw_uses_age_out_by_sends() {
    let mut kept = KeptStreams::default();
    let (used, idle) = ((0x1000, 16), (0x8000, 32));
    keep(&mut kept, used);
    keep(&mut kept, idle);
    for _ in 0..STREAM_KEPT_SENDS {
        assert!(kept.share(used, STAMP).is_some());
        kept.sent();
    }
    assert!(kept.since(idle).is_some(), "not yet a whole period unused");
    for _ in 0..STREAM_KEPT_SENDS {
        assert!(kept.share(used, STAMP).is_some());
        kept.sent();
    }
    assert!(kept.since(idle).is_none(), "unused for a whole period");
    assert!(kept.since(used).is_some(), "used each send");
    assert_eq!(kept.bytes(), 16);
}

#[test]
fn words_worked_out_from_kept_bytes_count_and_go_with_them() {
    let mut pool = Pool::default();
    let at = (0x1000, 64);
    let bytes: Vec<u8> = (0..64).collect();
    pool.streams.keep(at, &bytes, false, STAMP);
    let shared = StreamBytes::Kept(pool.streams.share(at, STAMP).expect("kept"));
    let view = BufferView {
        address: at.0,
        stride: 8,
        records: 8,
        data_format: 10,
        number_format: 4,
    };
    let key = (integers(&view).expect("an integer format"), 8, 0);
    let StreamBytes::Kept(words) = pool.stream_words((at, &shared), key) else {
        panic!("kept bytes give kept words");
    };
    assert_eq!(pool.streams.bytes(), 64 + words.len());
    pool.streams.keep(at, &[1; 64], false, STAMP);
    assert_eq!(pool.streams.bytes(), 64, "new bytes drop the old words");
}
