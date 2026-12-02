//! The measurements as a few short lines. A MB is 1,000,000 bytes.

use std::time::Duration;

use super::kinds::{KINDS, POINTS, SPANS};
use super::totals::{Amount, Reads, Totals};

fn join(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(", ")
}

fn time(time: &Duration) -> String {
    format!("{:.1} ms", time.as_secs_f64() * 1e3)
}

fn amount(Amount(count, bytes): Amount) -> String {
    format!("{count} ({:.1} MB)", bytes as f64 / 1e6)
}

/// The kind's repeated reads: every one, then the ones that each figure counts.
fn repeats(name: &str, reads: &Reads) -> String {
    let between = POINTS.iter().zip(reads.between);
    let between = between.filter(|(_, between)| between.0 != 0);
    let between = join(between.map(|(point, between)| format!("{point} {}", amount(between))));
    format!(
        "{name} again: {}, from {} of {} places; without a fence, wait or any write between {}, \
         or an overlapping write {}; with each between: [{between}]; also in the submit before \
         {}, with a flip between {}",
        amount(reads.again),
        reads.repeated,
        reads.places,
        amount(reads.no_write),
        amount(reads.no_overlap),
        amount(reads.before),
        amount(reads.before_flip)
    )
}

impl Totals {
    pub fn lines(&self) -> Vec<String> {
        let own: Duration = self.spans.iter().map(|(_, own)| *own).sum();
        let spans = SPANS.iter().zip(&self.spans);
        let spans = spans.map(|(name, (count, own))| format!("{count} {name} {}", time(own)));
        let kinds = || KINDS.iter().zip(&self.reads);
        let reads = kinds().map(|(name, reads)| {
            let Amount(count, bytes) = reads.all;
            let bytes = bytes as f64 / 1e6;
            format!("{count} {name} {bytes:.1} MB {}", time(&reads.time))
        });
        let same = kinds().map(|(name, reads)| {
            let Amount(count, bytes) = reads.same_draw;
            let bytes = bytes as f64 / 1e6;
            format!(
                "{count} {name} {bytes:.1} MB {}",
                time(&reads.same_draw_time)
            )
        });
        let same = format!("again in the same draw: {}", join(same));
        let points = POINTS.iter().zip(self.points);
        let points = points.map(|(name, count)| format!("{count} {name}"));
        let [first, next, again] = self.textures.map(|uses| {
            let [same, changed, new] = uses.map(amount);
            format!("{same} same, {changed} changed, {new} not kept")
        });
        let mut rest = Reads::default();
        for (_, reads) in kinds().skip(1) {
            rest.more(reads);
        }
        let programs: String = self
            .programs
            .iter()
            .map(|it| format!(" {it:016x}"))
            .collect();
        let [places, writes, hashes] = self.dropped;
        vec![
            format!(
                "times: {} submits {} = timers {} + phases {} + tracking {} + not timed {}",
                self.submits,
                time(&self.submitting),
                time(&own),
                time(&self.phases),
                time(&self.cost),
                time(&self.rest)
            ),
            format!("timers, each without those inside it: {}", join(spans)),
            format!("reads: {}", join(reads)),
            same,
            format!("points: {}", join(points)),
            repeats(KINDS[0], &self.reads[0]),
            repeats("other reads", &rest),
            format!(
                "texture compares: first in a submit, also used in the one before {next}; first, \
                 not used in the one before {first}; again {again}; new ranges that overlap \
                 another {}",
                amount(self.reads[0].overlapping)
            ),
            format!("dropped: {places} places or textures, {writes} writes, {hashes} programs"),
            format!("{} pixel programs loaded:{programs}", self.programs.len()),
        ]
    }
}
