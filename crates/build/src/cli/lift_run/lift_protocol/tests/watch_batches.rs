//! Opt-in release CPU comparison. The push case models already-clean stripes only;
//! the OS case uses this process's real watched pages. Neither runs a guest.

use std::hint::black_box;
use std::time::Instant;

use super::super::super::{harvest::Block, pages_of, push::Push};
use super::{GAP, Look, PAGE, ProcessMemory, Tracker, groups};
use os::watch::Stamp;

struct Clean;

impl Block for Clean {
    fn ready(&self) -> bool {
        true
    }
    fn faults(&self) -> u64 {
        0
    }
    fn clean_word(&self, _: u64) -> u64 {
        u64::MAX
    }
    fn armed_word(&self, _: u64) -> u64 {
        u64::MAX
    }
    fn armed(&self, _: u64) -> bool {
        true
    }
    fn plain(&self, _: u64) -> bool {
        true
    }
    fn lock(&self, _: u64) -> bool {
        unreachable!()
    }
    fn unlock(&self, _: u64) {
        unreachable!()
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
            let pages: Vec<_> = draw.iter().map(|(a, l, _)| pages_of(*a, *l)).collect();
            black_box(groups(&pages, GAP));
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
        let push = batch(Tracker::with_push(Push::new(Box::new(Clean))), 64);
        let os = batch(Tracker::default(), 16);
        eprintln!("{count} looks: prep {prep}, clean push {push}, OS {os} ns/draw");
    }
}
