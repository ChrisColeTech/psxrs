use super::Protections;

#[test]
fn word_snapshot_needs_explicit_full_rights_and_never_waits() {
    let rights = Protections::default();
    assert_eq!(rights.word_snapshot(8), "absent");
    rights.set(8, 3, 3).unwrap();
    assert_eq!(rights.word_snapshot(8), "partial");
    rights.set(8, 4, 0x11).unwrap();
    assert_eq!(rights.word_snapshot(8), "readonly");
    rights.set(8, 4, 0x20).unwrap();
    assert_eq!(rights.word_snapshot(8), "writable");
    let _held = rights.ranges().unwrap();
    assert_eq!(rights.word_snapshot(8), "rights-busy");
}

#[test]
fn the_latest_call_wins_and_the_rest_of_a_range_keeps_its_protection() {
    let kept = Protections::default();
    kept.set(0x4000, 0x10000, 0x33).expect("map");
    kept.set(0x8000, 0x4000, 0x11).expect("protect");
    let reported = |address| kept.reported(address).expect("reported");
    assert_eq!(reported(0x3fff), None);
    assert_eq!(reported(0x7fff), Some(0x33));
    assert_eq!(reported(0x8000), Some(0x11));
    assert_eq!(reported(0xbfff), Some(0x11));
    assert_eq!(reported(0xc000), Some(0x33));
    kept.forget(0x6000, 0x4000).expect("unmap");
    assert_eq!(reported(0x5fff), Some(0x33));
    assert_eq!(reported(0x6000), None);
    assert_eq!(reported(0x9fff), None);
    assert_eq!(reported(0xa000), Some(0x11));
    assert_eq!(reported(0x14000), None);
}

/// A cut over several ranges keeps both ends; 50,000 mappings one after another (GTA VI
/// makes 30,000 at start-up) take a moment, not one step per mapping already made.
#[test]
fn a_cut_keeps_both_ends_and_many_mappings_stay_cheap() {
    let kept = Protections::default();
    for index in 0..50_000u64 {
        kept.set(0x10_0000 + index * 0x4000, 0x4000, 0x33)
            .expect("map");
    }
    kept.set(0x10_2000, 0x8000, 0x11)
        .expect("protect across three");
    let reported = |address| kept.reported(address).expect("reported");
    assert_eq!(reported(0x10_1fff), Some(0x33));
    assert_eq!(reported(0x10_2000), Some(0x11));
    assert_eq!(reported(0x10_9fff), Some(0x11));
    assert_eq!(reported(0x10_a000), Some(0x33));
    kept.forget(0x10_0000, 50_000 * 0x4000).expect("unmap all");
    assert_eq!(reported(0x10_a000), None);
}

/// The pairs are the reference's console measurements (`reported_protection_adds_read...`).
#[test]
fn a_write_bit_is_reported_with_its_read_bit() {
    let kept = Protections::default();
    for (asked, reported) in [(0x12, 0x13), (0x20, 0x20), (0x82, 0xc3), (0x2a2, 0x3e3)] {
        kept.set(0x4000, 0x4000, asked).expect("protect");
        assert_eq!(kept.reported(0x4000).expect("reported"), Some(reported));
    }
}

#[test]
fn the_pages_allow_what_the_cpu_or_the_gpu_may_do() {
    let (read, write) = (Protections::READ, Protections::WRITE);
    for (asked, access) in [
        (0, 0),
        (0x11, read),
        (0x10, read),
        (0x12, read | write),
        (0x20, read | write),
        (0x05, read | Protections::EXECUTE),
        (0x40, 0),
    ] {
        assert_eq!(Protections::access(asked), access, "{asked:#x}");
    }
}

/// Only ranges with a GPU bit are the GPU's, ranges that meet are one run, and a protect that
/// takes the bits away takes the range out.
#[test]
fn the_gpu_runs_are_the_ranges_with_a_gpu_bit_joined() {
    let kept = Protections::default();
    kept.set(0x4000, 0x8000, 0x32).expect("map, CPU and GPU");
    kept.set(0xc000, 0x4000, 0x10).expect("map, GPU read only");
    kept.set(0x10000, 0x4000, 0x03).expect("map, CPU only");
    kept.set(0x20000, 0x8000, 0x20).expect("map, GPU write");
    let runs = kept.gpu_runs().expect("runs");
    assert_eq!(runs, vec![(0x4000, 0xc000), (0x20000, 0x8000)]);
    kept.set(0x6000, 0x2000, 0x03).expect("protect away");
    let runs = kept.gpu_runs().expect("runs");
    assert_eq!(
        runs,
        vec![(0x4000, 0x2000), (0x8000, 0x8000), (0x20000, 0x8000)]
    );
}
