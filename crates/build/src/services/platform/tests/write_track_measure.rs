//! The write-tracking bench's tools: the pipe to the runner side, timing, and the F2 bitmap look.

use std::io::{BufReader, Lines, Write};
use std::process::{ChildStdin, ChildStdout};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use super::child::RUNS;

const REPS: usize = 5;

pub(super) struct Runner {
    pub(super) input: ChildStdin,
    pub(super) lines: Lines<BufReader<ChildStdout>>,
}

impl Runner {
    /// Sends one command; returns the `wt` lines before its `wt ok`.
    pub(super) fn ask(&mut self, command: &str) -> Vec<String> {
        writeln!(self.input, "{command}").unwrap();
        self.input.flush().unwrap();
        self.until_ok()
    }

    pub(super) fn until_ok(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        for line in self.lines.by_ref() {
            let line = line.unwrap();
            match said(&line) {
                Some("ok") => return lines,
                Some(rest) => lines.push(rest.to_owned()),
                None => {}
            }
        }
        panic!("the runner side ended early");
    }

    /// The runner's first line, `wt region <hex> <pages>`: its fault region's address.
    pub(super) fn region(&mut self) -> usize {
        for line in self.lines.by_ref() {
            let line = line.unwrap();
            if let Some(rest) = said(&line).and_then(|said| said.strip_prefix("region ")) {
                let hex = rest.split_whitespace().next().unwrap();
                return usize::from_str_radix(hex, 16).unwrap();
            }
        }
        panic!("the runner side did not start");
    }
}

/// The runner's words in a line: after `wt `, which may follow libtest's "test … ... ".
fn said(line: &str) -> Option<&str> {
    line.find("wt ").map(|at| &line[at + 3..])
}

pub(super) fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// Mean ns of `calls` calls of `body`, median of REPS.
pub(super) fn time(calls: u32, mut body: impl FnMut(u32)) -> f64 {
    let times = (0..REPS).map(|_| {
        let start = Instant::now();
        (0..calls).for_each(&mut body);
        start.elapsed().as_secs_f64() * 1e9 / f64::from(calls)
    });
    median(times.collect())
}

/// The F2 look: is any page of `[page, page + run)` marked?
pub(super) fn any_marked(bitmap: &[AtomicU64], page: usize, run: usize) -> bool {
    let (first, last) = (page / 64, (page + run - 1) / 64);
    (first..=last).any(|word| {
        let low = if word == first { page % 64 } else { 0 };
        let high = if word == last {
            (page + run - 1) % 64
        } else {
            63
        };
        let mask = (u64::MAX >> (63 - high)) & (u64::MAX << low);
        bitmap[word].load(Ordering::Acquire) & mask != 0
    })
}

/// ns per bitmap look of each run length, at spread-out starts below `span` pages.
pub(super) fn checks(bitmap: &[AtomicU64], span: usize) -> Vec<f64> {
    let mut seed = 0x9E37_79B9_u64;
    let mut hits = 0u64;
    let costs = RUNS.map(|run| {
        time(100_000, |_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let page = (seed >> 33) as usize % (span - run + 1);
            hits += u64::from(any_marked(bitmap, page, run));
        })
    });
    std::hint::black_box(hits);
    costs.to_vec()
}
