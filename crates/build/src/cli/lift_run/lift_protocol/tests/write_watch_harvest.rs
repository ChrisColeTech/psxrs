#[cfg(windows)]
#[path = "write_watch_harvest_bench.rs"]
mod bench;
#[path = "write_watch_harvest_fake.rs"]
mod fake;
#[cfg(windows)]
#[path = "watch_push_reports.rs"]
mod reports;

use fake::{BASE, Fake};

use super::{Block, Counts, Hot, disarmed, harvest};
use crate::constants::track::{HOT_HARVESTS, HOT_SKIP, STRIPE_PAGES};

fn look(fake: &Fake, hot: &mut Hot, pages: std::ops::RangeInclusive<u64>) -> Vec<u64> {
    let mut written = Vec::new();
    harvest(
        fake,
        hot,
        (BASE, pages),
        &mut written,
        &mut Counts::default(),
    );
    assert!(fake.state().held.is_empty(), "every lock is released");
    written
}

#[test]
fn untracked_pages_are_written_and_armed_by_one_protection_after_it() {
    let fake = Fake::plain(10..14);
    let mut hot = Hot::default();
    assert_eq!(look(&fake, &mut hot, 10..=13), vec![10, 11, 12, 13]);
    let log = fake.state().log.clone();
    assert_eq!(
        log[0], "protect 10+4 false",
        "read-only before any page is armed"
    );
    assert_eq!(
        log[1..],
        [
            "armed 10 true",
            "armed 11 true",
            "armed 12 true",
            "armed 13 true"
        ]
    );
    assert!(
        look(&fake, &mut hot, 10..=13).is_empty(),
        "armed pages were not written since"
    );
}

#[test]
fn a_page_disarmed_by_a_write_is_written_again() {
    let fake = Fake::plain(0..8);
    let mut hot = Hot::default();
    look(&fake, &mut hot, 0..=7);
    fake.state().armed.remove(&5);
    assert_eq!(look(&fake, &mut hot, 0..=7), vec![5]);
    assert!(fake.armed(5));
}

#[test]
fn pages_that_are_not_plain_are_written_and_never_protected() {
    let fake = Fake::plain([1, 3]);
    let mut hot = Hot::default();
    assert_eq!(look(&fake, &mut hot, 0..=3), vec![0, 1, 2, 3]);
    assert_eq!(
        fake.state()
            .log
            .iter()
            .filter(|line| line.starts_with("protect"))
            .count(),
        2
    );
    assert!(fake.armed(1) && fake.armed(3) && !fake.armed(0) && !fake.armed(2));
    assert_eq!(look(&fake, &mut hot, 0..=3), vec![0, 2], "and stay written");
}

#[test]
fn a_refused_run_is_armed_page_by_page_and_a_refused_page_stops_being_plain() {
    let fake = Fake::plain(20..24);
    fake.state().refused.insert(22);
    let mut hot = Hot::default();
    assert_eq!(look(&fake, &mut hot, 20..=23).len(), 4);
    assert!(fake.armed(20) && fake.armed(21) && !fake.armed(22) && fake.armed(23));
    assert!(!fake.plain(22));
    fake.state().log.clear();
    assert_eq!(look(&fake, &mut hot, 20..=23), vec![22]);
    assert!(
        fake.state().log.is_empty(),
        "a page refused once is not tried every look"
    );
}

#[test]
fn a_page_written_at_every_look_is_left_unarmed_for_a_while() {
    let fake = Fake::plain([7]);
    let mut hot = Hot::default();
    for round in 1..=u32::from(HOT_HARVESTS) + u32::from(HOT_SKIP) + 1 {
        assert_eq!(look(&fake, &mut hot, 7..=7), vec![7], "round {round}");
        let armed = fake.armed(7);
        let expected =
            round < u32::from(HOT_HARVESTS) || round > u32::from(HOT_HARVESTS + HOT_SKIP);
        assert_eq!(armed, expected, "round {round}");
        fake.state().armed.remove(&7);
    }
    // Written once more after its last round, it is armed (a new streak), then quiet.
    assert_eq!(look(&fake, &mut hot, 7..=7), vec![7]);
    assert!(
        look(&fake, &mut hot, 7..=7).is_empty(),
        "a quiet page is armed again"
    );
}

#[test]
fn a_page_found_armed_between_writes_never_becomes_hot() {
    let fake = Fake::plain(7..=70);
    let mut hot = Hot::default();
    look(&fake, &mut hot, 7..=70);
    fake.state().armed.retain(|page| ![7, 70].contains(page));
    for round in 1..=u32::from(HOT_HARVESTS) * 3 {
        assert_eq!(look(&fake, &mut hot, 7..=70), vec![7, 70], "round {round}");
        assert!(
            fake.armed(7) && fake.armed(70),
            "round {round}: armed again"
        );
        // A quiet look: both found armed, which ends their streaks.
        assert!(look(&fake, &mut hot, 7..=70).is_empty());
        fake.state().armed.retain(|page| ![7, 70].contains(page));
    }
}

#[test]
fn a_look_over_whole_words_reports_only_the_written_pages_in_runs() {
    let fake = Fake::plain(0..200);
    let mut hot = Hot::default();
    look(&fake, &mut hot, 0..=199);
    for page in [3, 4, 63, 64, 65, 130] {
        fake.state().armed.remove(&page);
    }
    fake.state().log.clear();
    assert_eq!(look(&fake, &mut hot, 0..=199), vec![3, 4, 63, 64, 65, 130]);
    let protects: Vec<_> = fake
        .state()
        .log
        .iter()
        .filter(|l| l.starts_with("protect"))
        .cloned()
        .collect();
    assert_eq!(
        protects,
        [
            "protect 3+2 false",
            "protect 63+3 false",
            "protect 130+1 false"
        ]
    );
}

#[test]
fn a_stripe_whose_lock_cannot_be_had_is_written_whole() {
    let fake = Fake::plain(0..4);
    fake.state().stuck = true;
    let mut written = Vec::new();
    harvest(
        &fake,
        &mut Hot::default(),
        (BASE, 0..=3),
        &mut written,
        &mut Counts::default(),
    );
    assert_eq!(written, vec![0, 1, 2, 3]);
    assert!(fake.state().armed.is_empty() && fake.state().log.is_empty());
}

#[test]
fn looks_across_stripes_take_each_lock_in_turn() {
    let first = STRIPE_PAGES - 2;
    let fake = Fake::plain(first..first + 4);
    let written = look(&fake, &mut Hot::default(), first..=first + 3);
    assert_eq!(written.len(), 4);
    let protects: Vec<_> = fake
        .state()
        .log
        .iter()
        .filter(|l| l.starts_with("protect"))
        .cloned()
        .collect();
    assert_eq!(
        protects,
        [
            format!("protect {first}+2 false"),
            format!("protect {STRIPE_PAGES}+2 false")
        ]
    );
}

#[test]
fn a_host_write_runs_with_its_pages_disarmed_and_writable_and_the_locks_held() {
    let fake = Fake::plain(0..8);
    look(&fake, &mut Hot::default(), 0..=7);
    fake.state().log.clear();
    let wrote = disarmed(&fake, (BASE, 2..=4), || {
        let state = fake.state();
        assert!(state.held.contains(&0), "the write runs under the lock");
        assert!(!state.armed.contains(&2) && !state.armed.contains(&4));
        assert!(state.armed.contains(&1) && state.armed.contains(&5));
        "wrote"
    });
    assert_eq!(wrote, "wrote");
    assert_eq!(
        fake.state().log[0],
        "protect 2+3 true",
        "writable before it is disarmed"
    );
    assert!(fake.state().held.is_empty());
    assert_eq!(look(&fake, &mut Hot::default(), 0..=7), vec![2, 3, 4]);
}
