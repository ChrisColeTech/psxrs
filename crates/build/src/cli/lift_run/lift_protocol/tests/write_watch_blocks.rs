use std::ops::RangeInclusive;
use std::time::Instant;

use super::super::Pages;
use crate::constants::guest::{WATCH_BLOCK_PAGES, WATCH_REMEMBERED};

/// What every page's own number says, without the blocks.
fn naive(pages: &Pages, range: RangeInclusive<u64>, since: u64) -> Vec<u64> {
    let listed = pages.last.range(range);
    listed
        .filter(|(_, epoch)| **epoch > since)
        .map(|(page, _)| *page)
        .collect()
}

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

#[test]
fn the_blocks_answer_as_every_page_would() {
    let mut pages = Pages::default();
    let mut seed = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..2_000 {
        let at = next(&mut seed) % 20_000;
        let count = next(&mut seed) % 40;
        pages.record(at..at + count);
    }
    for _ in 0..20_000 {
        let start = next(&mut seed) % 20_000;
        let range = start..=start + next(&mut seed) % 600;
        let since = next(&mut seed) % 2_100;
        let listed: Vec<u64> = pages.listed_after(range.clone(), since).collect();
        assert_eq!(
            listed,
            naive(&pages, range.clone(), since),
            "{range:?} {since}"
        );
        assert_eq!(pages.unchanged(range, since), listed.is_empty());
    }
}

#[test]
fn a_page_listed_after_the_stamp_is_found_at_either_end_of_its_block() {
    let mut pages = Pages::default();
    let first = pages.record(0..4 * WATCH_BLOCK_PAGES);
    for page in [WATCH_BLOCK_PAGES, 2 * WATCH_BLOCK_PAGES - 1] {
        let mut later = Pages::default();
        later.record(0..4 * WATCH_BLOCK_PAGES);
        later.record([page]);
        assert!(!later.unchanged(0..=4 * WATCH_BLOCK_PAGES, first), "{page}");
        assert!(later.unchanged(0..=page - 1, first), "{page}");
        assert!(
            later.unchanged(page + 1..=4 * WATCH_BLOCK_PAGES, first),
            "{page}"
        );
    }
    assert!(pages.unchanged(0..=4 * WATCH_BLOCK_PAGES, first));
}

#[test]
fn a_start_over_forgets_the_blocks_with_the_pages() {
    let mut pages = Pages::default();
    pages.record(0..WATCH_REMEMBERED as u64);
    let after = pages.record([5]);
    assert!(
        pages
            .blocks
            .iter()
            .all(|epoch| *epoch == 0 || *epoch == after)
    );
    assert!(
        !pages.unchanged(0..=10, after - 1),
        "older than the start-over"
    );
}

/// A combat look: 440 pages last listed long ago, among a million pages remembered.
#[test]
fn a_clean_look_costs_a_compare_a_block() {
    let mut pages = Pages::default();
    for at in (0..WATCH_REMEMBERED as u64 - 8192).step_by(4096) {
        pages.record(at..at + 4096);
    }
    let since = pages.record([]);
    assert!(pages.last.len() > 1_000_000, "every page is remembered");
    let started = Instant::now();
    let mut unchanged = 0;
    for round in 0..10_000u64 {
        let start = (round * 7_919) % 900_000;
        unchanged += u32::from(pages.unchanged(start..=start + 439, since));
    }
    let each = started.elapsed().as_secs_f64() * 1e9 / 10_000.0;
    let started = Instant::now();
    for round in 0..10_000u64 {
        let start = (round * 7_919) % 900_000;
        unchanged += u32::from(naive(&pages, start..=start + 439, since).is_empty());
    }
    let paged = started.elapsed().as_secs_f64() * 1e9 / 10_000.0;
    println!("a clean 440-page look: {each:.0} ns by block, {paged:.0} ns page by page");
    assert_eq!(unchanged, 20_000);
}
