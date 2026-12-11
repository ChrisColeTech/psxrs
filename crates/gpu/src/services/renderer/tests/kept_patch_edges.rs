//! Late differences and faults must not re-read or corrupt an immutable kept snapshot.
use super::*;
use crate::constants::TEXTURE_BLOCK_BYTES;

#[test]
fn a_later_difference_preserves_earlier_equal_spans_without_reading_them_twice() {
    let guest = Guest::new(Some(vec![(0x1000, 0x100), (0x2000, 0x100)]));
    let kept = kept_with_stale(&guest, (0, 0x4000), &[0x2005]);
    let snapshot = kept.clone();
    let mut pool = Pool::default();
    let patch = patched(
        &kept,
        (&guest, &mut pool),
        (0, 0x4000),
        (STAMP, Kind::Textures),
    )
    .expect("read")
    .expect("known ranges");
    assert_eq!(patch.bytes, guest.bytes);
    assert_eq!(kept, snapshot, "queued users keep their original snapshot");
    assert_eq!(guest.reads(), vec![(0x1000, 0x100), (0x2000, 0x100)]);
    assert_eq!(patch.differ, vec![(0x2000, 0x100)]);
}

#[test]
fn a_failed_dirty_read_propagates_before_or_after_materialization() {
    for stale in [&[][..], &[0x1005][..]] {
        let mut guest = Guest::new(Some(vec![(0x1000, 0x100), (0x2000, 0x100)]));
        guest.refused = Some(0x2000);
        let kept = kept_with_stale(&guest, (0, 0x4000), stale);
        let snapshot = kept.clone();
        let mut pool = Pool::default();
        let error = patched(
            &kept,
            (&guest, &mut pool),
            (0, 0x4000),
            (STAMP, Kind::Textures),
        )
        .err()
        .expect("read fails");
        assert!(error.to_string().contains("0x2000"), "{error}");
        assert_eq!(kept, snapshot);
        assert_eq!(guest.reads(), vec![(0x1000, 0x100), (0x2000, 0x100)]);
    }
}

#[test]
fn a_large_equal_dirty_span_uses_bounded_reads_without_full_replacement() {
    let count = TEXTURE_BLOCK_BYTES * 3 + 17;
    let mut guest = Guest::new(Some(vec![(0, count as u64)]));
    guest.bytes.resize(count, 42);
    let kept = guest.bytes.clone();
    let mut pool = Pool::default();
    let patch = patched(
        &kept,
        (&guest, &mut pool),
        (0, count as u64),
        (STAMP, Kind::Textures),
    )
    .expect("read")
    .expect("known range");
    assert!(patch.bytes.is_empty());
    let reads = guest.reads();
    assert_eq!(reads.iter().map(|(_, size)| size).sum::<usize>(), count);
    assert!(reads.iter().all(|(_, size)| *size <= TEXTURE_BLOCK_BYTES));
    assert!(
        reads
            .windows(2)
            .all(|pair| pair[0].0 + pair[0].1 as u64 == pair[1].0)
    );
}

#[test]
fn a_range_overflow_does_not_read_wrapped_addresses() {
    let guest = Guest::new(Some(vec![(u64::MAX - 8, 32)]));
    let mut pool = Pool::default();
    let found = patched(
        &[0; 16],
        (&guest, &mut pool),
        (u64::MAX - 8, 16),
        (STAMP, Kind::Textures),
    )
    .expect("unknown rather than wrapped");
    assert!(found.is_none());
    assert!(guest.reads().is_empty());
}

#[test]
fn an_equal_stream_result_still_returns_all_owned_bytes() {
    let guest = Guest::new(Some(vec![(0x1000, 0x100)]));
    let kept = guest.bytes.clone();
    let mut pool = Pool::default();
    let bytes = changed_bytes(
        Some((&kept, STAMP)),
        (&guest, &mut pool),
        (0, kept.len() as u64),
        (Kind::Streams, Watching::Streams, false),
    )
    .expect("owned stream bytes");
    assert_eq!(bytes, kept);
    assert_eq!(guest.reads(), vec![(0x1000, 0x100)]);
}
