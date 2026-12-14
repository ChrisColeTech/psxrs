//! `PSXRS_LIFT_PROGRESS` for the GPU: about every ten seconds, how many submits and flips the
//! title made and how long the host took over them, so a slow frame can be told apart from a
//! slow renderer. The times include waiting for the renderer's lock.

mod apr;
mod audio;
mod group;
mod memory;

use group::{Clock, Group};
use memory::{draw_buffers, host_imports, new_targets, stream_copies};
use std::io::Write;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const INTERVAL: Duration = Duration::from_secs(10);

static RATE: LazyLock<Option<Mutex<Rate>>> = LazyLock::new(|| {
    std::env::var_os("PSXRS_LIFT_PROGRESS").map(|level| {
        // `PSXRS_DIAG_PLAIN_PROGRESS=1`, a developer's comparison: the frame-time lines
        // without the renderer's detailed timers, whose clock reads are themselves in the
        // frame (docs/waves/FPS-FL.md).
        if std::env::var("PSXRS_DIAG_PLAIN_PROGRESS").is_ok_and(|it| it == "1") {
            return Mutex::new(Rate::new(Instant::now()));
        }
        // `2`: also the fine timers, per read, binding and look (gpu `measured/level.rs`).
        gpu::start_measuring(level == "2");
        let mut rate = Rate::new(Instant::now());
        rate.clock = Clock::enabled(rate.since);
        Mutex::new(rate)
    })
});

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Submit,
    Flip,
}

struct Rate {
    since: Instant,
    clock: Option<Clock>,
    /// How many, and how long they took: submits, then flips.
    done: [(u32, Duration); 2],
    /// When the last flip ended (in an earlier interval too), and the times between flips.
    flipped: Option<Instant>,
    frames: Vec<Duration>,
}

impl Rate {
    fn new(since: Instant) -> Self {
        Self {
            since,
            clock: None,
            done: [(0, Duration::ZERO); 2],
            flipped: None,
            frames: Vec::new(),
        }
    }

    /// Adds one that took `took` and ended at `now`. At the end of an interval, its line, whose
    /// submits include the PS5 command buffers `ps5` gives for the interval (count and time,
    /// asked for only then): a PS5 title's submissions never reach `Kind::Submit`.
    fn add(
        &mut self,
        kind: Kind,
        took: Duration,
        now: Instant,
        ps5: impl FnOnce() -> (u64, Duration),
    ) -> Option<(String, Option<Group>)> {
        let (count, total) = &mut self.done[kind as usize];
        *count += 1;
        *total += took;
        if matches!(kind, Kind::Flip)
            && let Some(last) = self.flipped.replace(now)
        {
            self.frames.push(now.saturating_duration_since(last));
        }
        let length = now.saturating_duration_since(self.since);
        if length < INTERVAL {
            return None;
        }
        let [(submits, submitting), (flips, flipping)] = self.done;
        let (buffers, building) = ps5();
        let (submits, submitting) = (u64::from(submits) + buffers, submitting + building);
        let ps5 = if buffers > 0 {
            format!(" ({buffers} of them PS5 command buffers)")
        } else {
            String::new()
        };
        let spread = spread(std::mem::take(&mut self.frames));
        let group = self
            .clock
            .as_mut()
            .map(|c| c.close(self.since, now, flips, kind));
        self.since = now;
        self.done = [(0, Duration::ZERO); 2];
        let line = format!(
            "lift progress graphics: {submits} submits{ps5} took {} ms and {flips} flips {} ms in \
             {} ms; {spread}\n",
            submitting.as_millis(),
            flipping.as_millis(),
            length.as_millis()
        );
        Some((line, group))
    }
}

/// The times between flips: the least, the median, the 95th percentile and the most.
fn spread(mut frames: Vec<Duration>) -> String {
    frames.sort_unstable();
    // The nearest rank: the value that this percentage of them is at or below.
    let rank = |percent: usize| frames.get((frames.len() * percent).div_ceil(100).max(1) - 1);
    let (Some(least), Some(middle), Some(high), Some(most)) =
        (rank(0), rank(50), rank(95), rank(100))
    else {
        return "no frame times".to_owned();
    };
    let shown = [least, middle, high, most].map(|time| format!("{:.1}", time.as_secs_f64() * 1e3));
    let [least, middle, high, most] = shown;
    let count = frames.len();
    format!(
        "{count} frame times: least {least} ms, median {middle} ms, 95% {high} ms, most {most} ms"
    )
}

/// Renderer phases since their previous swaps, which can lag the rate reset.
fn phases(taken: &[(&str, u64, Duration)]) -> String {
    let each = taken.iter();
    let each = each.map(|(name, count, total)| format!("{count} {name} {} ms", total.as_millis()));
    let each = each.collect::<Vec<_>>().join(", ");
    format!("lift progress renderer: {each}\n")
}

/// Why the renderer's batches of draws ended in the same interval, each reason with its
/// batches and their draws. Reasons that ended none are left out.
fn batches(taken: &[(&str, u64, u64)]) -> String {
    let each = taken.iter().filter(|(_, batches, _)| *batches > 0);
    let each = each.map(|(name, batches, draws)| format!("{batches} {name} ({draws} draws)"));
    let each = Some(each.collect::<Vec<_>>().join(", ")).filter(|each| !each.is_empty());
    let each = each.unwrap_or_else(|| "none".to_owned());
    format!("lift progress batches ended by: {each}\n")
}

/// Does `work`, and counts it with its time when the switch is set, but counts only a result
/// that is `counted`: work that found nothing to do is not one. (`frame_rows::measure` is the
/// callers' entry point.)
pub(super) fn measure_when<T>(
    kind: Kind,
    work: impl FnOnce() -> T,
    counted: impl FnOnce(&T) -> bool,
) -> T {
    let Some(rate) = RATE.as_ref() else {
        return work();
    };
    let start = Instant::now();
    let result = work();
    if !counted(&result) {
        return result;
    }
    let mut taken = None;
    let line = rate.lock().ok().and_then(|mut rate| {
        let now = Instant::now();
        rate.add(kind, now - start, now, || {
            let times = gpu::take_gfx10_times();
            taken = Some(times);
            (times.buffers.count, times.buffers.time)
        })
    });
    if let Some((mut line, group)) = line {
        let (renderer, swaps) = group::sample(&group, gpu::take_phases);
        line.push_str(&phases(&renderer));
        line.push_str(&batches(&gpu::take_flushes()));
        line.push_str(&super::batch_times::line(&gpu::take_batch_times()));
        line.push_str(&gpu::gpu_gaps_line());
        line.push_str(&gpu::gpu_pstate_line());
        let times = taken.unwrap_or_else(gpu::take_gfx10_times);
        let repeats = gpu::take_gfx10_textures();
        line.push_str(&super::gfx10_times::line(&times, &repeats));
        line.push_str(&gpu::watch_check_lines());
        line.push_str(&gpu::wait_line());
        #[cfg(not(windows))]
        line.push_str(&super::single_process::progress_line());
        line.push_str(&gpu::present_split_line());
        line.push_str(&new_targets(&gpu::take_new_targets()));
        line.push_str(&draw_buffers(&gpu::take_draw_buffers()));
        line.push_str(&stream_copies(&gpu::take_stream_copies()));
        line.push_str(&host_imports(&gpu::take_host_imports()));
        line.push_str(&audio::lines(&os::AudioUse::take()));
        line.push_str(&apr::line(&os::AprUse::take(), &os::ReadOrder::take()));
        group::finish(&mut line, group, swaps, gpu::take_measures);
        // One write, so another writer of the log cannot land inside the line.
        let _ = std::io::stderr().write_all(line.as_bytes());
    }
    result
}

#[cfg(test)]
#[path = "tests/graphics_rate.rs"]
mod tests;
