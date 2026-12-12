//! Why the command thread waited for the binding thread (`platform/lent_memory.rs`,
//! `docs/waves/FLWIN-BIND.md`): each drain that had draws to wait for, by its cause, with the
//! draws it waited for and its time. Counted always (a drain with nothing handed off is not
//! one), printed with the progress lines and reset by each line.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// By cause: drains, draws waited for, nanoseconds.
static DRAINS: Mutex<BTreeMap<&'static str, [u64; 3]>> = Mutex::new(BTreeMap::new());

/// A drain for `why` waited for `draws` handed off since the last one, for `took`.
pub(crate) fn drained(why: &'static str, draws: usize, took: Duration) {
    let mut drains = DRAINS.lock().unwrap_or_else(PoisonError::into_inner);
    let counts = drains.entry(why).or_default();
    counts[0] += 1;
    counts[1] += draws as u64;
    counts[2] += took.as_nanos() as u64;
}

/// By outcome: image dispatches with no memory write made later, or why not
/// (`renderer/compute_wave_later.rs`).
static LATER: Mutex<BTreeMap<&'static str, u64>> = Mutex::new(BTreeMap::new());

/// An image dispatch was made later (`why` "made") or was not, for `why`.
pub(crate) fn later(why: &'static str) {
    *LATER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(why)
        .or_default() += 1;
}

/// The line since the last one; none when no drain waited for a draw. The image dispatches
/// made later or not follow, after a semicolon.
pub(super) fn line() -> Option<String> {
    let taken = std::mem::take(&mut *DRAINS.lock().unwrap_or_else(PoisonError::into_inner));
    let later = std::mem::take(&mut *LATER.lock().unwrap_or_else(PoisonError::into_inner));
    let later: Vec<String> = later.iter().map(|(why, n)| format!("{n} {why}")).collect();
    let later = (!later.is_empty()).then(|| format!("; images later: {}", later.join(", ")));
    text(&taken).map(|line| line + &later.unwrap_or_default())
}

fn text(drains: &BTreeMap<&'static str, [u64; 3]>) -> Option<String> {
    let each = drains.iter().map(|(why, [count, draws, nanos])| {
        let ms = *nanos as f64 / 1e6;
        format!("{count} {why} ({draws} draws, {ms:.1} ms)")
    });
    let each: Vec<String> = each.collect();
    (!each.is_empty()).then(|| format!("bind drains: {}", each.join(", ")))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::text;

    #[test]
    fn the_line_gives_each_cause_its_drains_draws_and_time() {
        let mut drains = BTreeMap::new();
        drains.insert("a dispatch", [2, 30, 1_500_000]);
        drains.insert("a send", [1, 4, 0]);
        let line = text(&drains).expect("a line");
        let want = "bind drains: 2 a dispatch (30 draws, 1.5 ms), 1 a send (4 draws, 0.0 ms)";
        assert_eq!(line, want);
        assert_eq!(text(&BTreeMap::new()), None);
    }
}
