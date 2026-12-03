use std::time::Duration;

use super::{Phase, Totals};

/// A phase's time is its own, its result is passed on, and taking the totals clears them.
/// (Its own totals: device tests of the same program may draw meanwhile.)
#[test]
fn phases_are_counted_apart_and_taken_once() {
    let totals = Totals::new();
    let pause = Duration::from_millis(20);
    assert_eq!(totals.timed(Phase::Draws, 1, || 7), 7);
    totals.timed(Phase::Draws, 1, || std::thread::sleep(pause));
    totals.timed(Phase::Present, 1, || ());
    let taken = totals.take();
    let found = |name| taken.iter().find(|phase| phase.0 == name).copied();
    let draws = found("draws").unwrap_or_default();
    let present = found("present").unwrap_or_default();
    assert_eq!((draws.1, present.1), (2, 1));
    assert_eq!(found("programs"), Some(("programs", 0, Duration::ZERO)));
    assert!(draws.2 >= pause && present.2 < pause, "{taken:?}");
    let again = totals.take();
    assert!(again.iter().all(|phase| phase.1 == 0 && phase.2.is_zero()));
}

/// Each kind of release is counted under its own name, which the summary's pattern reads
/// (`[a-z-]+`), and no two phases share a name.
#[test]
fn release_kinds_have_names_of_their_own() {
    let totals = Totals::new();
    let kinds = [
        (Phase::ReleaseViews, "release-views"),
        (Phase::ReleaseSamplers, "release-samplers"),
        (Phase::ReleaseParts, "release-parts"),
        (Phase::ReleaseTextures, "release-textures"),
        (Phase::ReleaseOthers, "release-others"),
        (Phase::Releases, "releases"),
    ];
    for (times, (phase, _)) in (1..).zip(kinds) {
        (0..times).for_each(|_| totals.timed(phase, 1, || ()));
    }
    let taken = totals.take();
    for (times, (_, name)) in (1..).zip(kinds) {
        let found = taken.iter().find(|phase| phase.0 == name);
        assert_eq!(found.map(|phase| phase.1), Some(times), "{name}");
    }
    let mut names: Vec<_> = taken.iter().map(|phase| phase.0).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), taken.len());
    let summary = |name: &str| name.chars().all(|it| it.is_ascii_lowercase() || it == '-');
    assert!(names.iter().all(|name| summary(name)));
}

#[test]
fn overlap_dependency_wait_time_does_not_count_a_second_batch() {
    let totals = Totals::new();
    let pause = Duration::from_millis(1);
    totals.timed(Phase::Batches, 0, || std::thread::sleep(pause));
    totals.timed(Phase::Batches, 1, || ());
    let taken = totals.take();
    let batch = taken.iter().find(|row| row.0 == "batches").unwrap();
    assert_eq!(batch.1, 1);
    assert!(batch.2 >= pause);
}
