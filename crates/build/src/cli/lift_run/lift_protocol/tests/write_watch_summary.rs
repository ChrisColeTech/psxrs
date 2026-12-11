//! The stripe summary against the truth (docs/waves/FLWIN.md C4): random guest writes, host
//! writes and looks over four stripes. Every page written since its last report must be in the
//! next look's report over it (no stale answer), and once nothing is written, looks pass the
//! stripes without walking them.

// The harvest tests' fake block; its items are private to their module there, so it is loaded
// here as well rather than shared.
#[allow(clippy::duplicate_mod)]
#[path = "write_watch_harvest_fake.rs"]
mod fake;

use std::collections::BTreeSet;

use fake::{BASE, Fake};

use super::super::{Counts, Hot, harvest};
use super::disarmed;
use crate::constants::track::STRIPE_PAGES;

const PAGES: u64 = 4 * STRIPE_PAGES;

/// xorshift64: the same sequence every run.
struct Random(u64);
impl Random {
    fn next(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

fn look(
    fake: &Fake,
    hot: &mut Hot,
    pages: std::ops::RangeInclusive<u64>,
    c: &mut Counts,
) -> Vec<u64> {
    let mut written = Vec::new();
    harvest(fake, hot, (BASE, pages), &mut written, c);
    assert!(fake.state().held.is_empty(), "every lock is released");
    written
}

#[test]
fn no_look_misses_a_write_and_clean_stripes_are_passed() {
    let fake = Fake::plain(0..PAGES);
    let (mut hot, mut random, mut counts) = (
        Hot::default(),
        Random(0x9e37_79b9_7f4a_7c15),
        Counts::default(),
    );
    // Pages written (or never reported) since their last report: the truth a look must cover.
    let mut truth: BTreeSet<u64> = (0..PAGES).collect();
    for _ in 0..4000 {
        match random.next(10) {
            0..=3 => {
                let page = random.next(PAGES);
                fake.guest_write(page);
                truth.insert(page);
            }
            4 => {
                let first = random.next(PAGES - 8);
                let pages = first..=first + random.next(8);
                disarmed(&fake, (BASE, pages.clone()), || ());
                truth.extend(pages);
            }
            _ => {
                let first = random.next(PAGES);
                let last = (first + random.next(3 * STRIPE_PAGES)).min(PAGES - 1);
                let reported: BTreeSet<u64> = look(&fake, &mut hot, first..=last, &mut counts)
                    .into_iter()
                    .collect();
                let owed: Vec<u64> = truth.range(first..=last).copied().collect();
                for page in &owed {
                    assert!(reported.contains(page), "page {page} written, not reported");
                }
                for page in owed {
                    truth.remove(&page);
                }
            }
        }
    }
    // Quiet: two looks over everything arm and settle every stripe, then none is walked.
    look(&fake, &mut hot, 0..=PAGES - 1, &mut counts);
    look(&fake, &mut hot, 0..=PAGES - 1, &mut counts);
    let before = counts.0[5];
    let quiet = look(&fake, &mut hot, 0..=PAGES - 1, &mut counts);
    assert!(quiet.is_empty(), "nothing written: {quiet:?}");
    assert_eq!(counts.0[5] - before, 4, "all four stripes passed clean");
    // A guest write clears its stripe's summary; the next look walks it and reports the page.
    fake.guest_write(STRIPE_PAGES + 7);
    assert_eq!(
        look(&fake, &mut hot, 0..=PAGES - 1, &mut counts),
        [STRIPE_PAGES + 7]
    );
}

/// A page's streak of written looks ends when its stripe settles clean, though the look that
/// settled it did not cover the page: otherwise a later write makes it hot (left unarmed and
/// reported written at every look) from looks that never saw it. Phase 2's first pier run
/// with the summary left 390,248 hot pages unarmed against about 15,000 before.
#[test]
fn a_stripe_that_settles_ends_its_pages_streaks() {
    use crate::constants::track::HOT_HARVESTS;
    let fake = Fake::plain(0..STRIPE_PAGES);
    let (mut hot, mut counts) = (Hot::default(), Counts::default());
    let page = 5;
    for _ in 0..HOT_HARVESTS - 1 {
        fake.guest_write(page);
        look(&fake, &mut hot, page..=page, &mut counts);
    }
    // Every other page armed by a look past `page`; the stripe settles.
    look(&fake, &mut hot, page + 1..=STRIPE_PAGES - 1, &mut counts);
    look(&fake, &mut hot, 0..=page - 1, &mut counts);
    assert!(fake.state().clean.contains(&0), "the stripe settled clean");
    fake.guest_write(page);
    assert_eq!(look(&fake, &mut hot, page..=page, &mut counts), [page]);
    assert!(
        look(&fake, &mut hot, page..=page, &mut counts).is_empty(),
        "armed again, not hot: its streak began anew"
    );
}
