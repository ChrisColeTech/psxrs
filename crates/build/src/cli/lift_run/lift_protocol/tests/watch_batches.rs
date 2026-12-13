//! Opt-in release CPU comparison. The push case models already-clean stripes only;
//! the OS case uses this process's real watched pages. Neither runs a guest.

use std::hint::black_box;
use std::time::Instant;

use super::super::super::{harvest::Block, push::Push};
use super::{GAP, Look, PAGE, ProcessMemory, Tracker, groups, members};
use os::watch::Stamp;

/// An optional uncovered last page of stripe zero forces an armed-word walk
/// for the small bindings. None of the benchmark's looks reach that page.
struct Clean {
    partial: bool,
}

impl Block for Clean {
    fn ready(&self) -> bool {
        true
    }
    fn faults(&self) -> u64 {
        0
    }
    fn clean_word(&self, word: u64) -> u64 {
        u64::MAX - u64::from(self.partial && word == 0)
    }
    fn armed_word(&self, word: u64) -> u64 {
        let last = crate::constants::track::STRIPE_PAGES / 64 - 1;
        u64::MAX >> u32::from(self.partial && word == last)
    }
    fn armed(&self, _: u64) -> bool {
        true
    }
    fn plain(&self, _: u64) -> bool {
        true
    }
    fn lock(&self, stripe: u64) -> bool {
        assert!(self.partial && stripe == 0);
        true
    }
    fn unlock(&self, stripe: u64) {
        assert!(self.partial && stripe == 0);
    }
    fn set_armed(&self, _: u64, _: bool) {
        unreachable!()
    }
    fn set_plain(&self, _: u64, _: bool) {
        unreachable!()
    }
    fn set_clean(&self, _: u64, _: bool) {
        unreachable!()
    }
    fn protect(&self, _: u64, _: u64, _: u64, _: bool) -> bool {
        unreachable!()
    }
}

// Small buffers/streams sharing pages, larger separated textures, repeated bindings.
fn draws(count: usize) -> Vec<Vec<Look>> {
    (0..64)
        .map(|d| {
            (0..count)
                .map(|i| {
                    let id = (i * 7 + d) % count;
                    let (page, bytes) = match id % 4 {
                        0 => (id * 96, PAGE * 32),
                        1 => (3, 64),
                        2 => (id * 96, PAGE * 2),
                        _ => (id, PAGE / 2),
                    };
                    let since = Stamp {
                        epoch: 0,
                        layout: 0,
                    };
                    ((page + d) as u64 * PAGE + 32, bytes, Some(since))
                })
                .collect()
        })
        .collect()
}

fn median(draws: &[Vec<Look>], rounds: usize, mut run: impl FnMut(&[Look])) -> u128 {
    let mut times = [0; 7];
    for sample in &mut times {
        let start = Instant::now();
        for _ in 0..rounds {
            for draw in draws {
                run(black_box(draw));
            }
        }
        *sample = start.elapsed().as_nanos() / (draws.len() * rounds) as u128;
    }
    times.sort_unstable();
    times[times.len() / 2]
}

#[test]
fn batch_cost_when_enabled() {
    if std::env::var_os("PSXRS_LIFT_BENCH").is_none() {
        return;
    }
    let memory = ProcessMemory::this_process().unwrap();
    let base = crate::services::platform::watched_pages(4096);
    assert_ne!(base, 0);
    for count in [1, 4, 12, 20, 32] {
        let draws = draws(count);
        let prep = median(&draws, 256, |draw| {
            black_box(groups(members(draw), GAP));
        });
        let batch = |tracker: Tracker, rounds| {
            let warm = tracker.watch_many(&memory, base, &draws[0]);
            assert!(warm.iter().all(|w| w.stamp.is_some()));
            let time = median(&draws, rounds, |draw| {
                black_box(tracker.watch_many(&memory, base, draw));
            });
            assert!(
                tracker
                    .watch_many(&memory, base, &draws[0])
                    .iter()
                    .all(|w| w.stamp.is_some())
            );
            time
        };
        let push = |partial| {
            batch(
                Tracker::with_push(Push::new(Box::new(Clean { partial }))),
                128,
            )
        };
        let (clean, partial) = (push(false), push(true));
        let os = batch(Tracker::default(), 16);
        eprintln!("{count} looks: prep {prep}, clean {clean}, partial {partial}, OS {os} ns/draw");
    }
}
