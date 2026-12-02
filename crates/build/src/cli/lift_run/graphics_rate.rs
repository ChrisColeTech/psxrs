//! `PSXRS_LIFT_PROGRESS` for the GPU: about every ten seconds, how many submits and flips the
//! title made and how long the host took over them, so a slow frame can be told apart from a
//! slow renderer. The times include waiting for the renderer's lock.

use std::io::Write;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const INTERVAL: Duration = Duration::from_secs(10);

static RATE: LazyLock<Option<Mutex<Rate>>> = LazyLock::new(|| {
    std::env::var_os("PSXRS_LIFT_PROGRESS").map(|_| {
        gpu::start_measuring();
        Mutex::new(Rate::new(Instant::now()))
    })
});

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Submit,
    Flip,
}

struct Rate {
    since: Instant,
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
            done: [(0, Duration::ZERO); 2],
            flipped: None,
            frames: Vec::new(),
        }
    }

    /// Adds one that took `took` and ended at `now`. At the end of an interval, its line.
    fn add(&mut self, kind: Kind, took: Duration, now: Instant) -> Option<String> {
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
        let spread = spread(std::mem::take(&mut self.frames));
        let flipped = self.flipped;
        *self = Self {
            flipped,
            ..Self::new(now)
        };
        Some(format!(
            "lift progress graphics: {submits} submits took {} ms and {flips} flips {} ms in {} ms; \
             {spread}\n",
            submitting.as_millis(),
            flipping.as_millis(),
            length.as_millis()
        ))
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

/// The renderer's own split of the same interval.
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

/// The render targets made in the same interval, zeros included.
fn new_targets(made: &gpu::NewTargets) -> String {
    format!(
        "lift progress new targets: {} made, {} of them in another's place, {} ms\n",
        made.made,
        made.replaced,
        made.time.as_millis()
    )
}

/// The draw-data buffers made and freed in the same interval.
fn draw_buffers(used: &gpu::DrawBuffers) -> String {
    let megabytes = |bytes: u64| bytes as f64 / f64::from(1 << 20);
    format!(
        "lift progress draw buffers: {} made, {:.1} MB, {} ms; {} freed, {:.1} MB, {} ms\n",
        used.made,
        megabytes(used.made_bytes),
        used.made_time.as_millis(),
        used.freed,
        megabytes(used.freed_bytes),
        used.freed_time.as_millis()
    )
}

/// The device's copies of kept streams uploaded in the same interval (BATCH.md, W-BATCH (c)).
fn stream_copies(copies: &gpu::StreamCopies) -> String {
    let megabytes = copies.bytes as f64 / f64::from(1 << 20);
    format!(
        "lift progress kept stream copies: {} uploaded, {megabytes:.1} MB, {} ms\n",
        copies.uploaded,
        copies.time.as_millis()
    )
}

/// What the audio devices were given in the same interval.
fn audio(used: &os::AudioUse) -> String {
    format!(
        "lift progress audio: {} devices opened so far; {} buffers ({} silent), {} ms of sound; \
         {} found their device with nothing left to play\n",
        used.opened, used.buffers, used.silent, used.milliseconds, used.empty
    )
}

/// Does `work`, and counts it with its time when the switch is set.
pub(super) fn measure<T>(kind: Kind, work: impl FnOnce() -> T) -> T {
    measure_when(kind, work, |_| true)
}

/// As `measure`, but counts only a result that is `counted`: work that found nothing to do is
/// not one.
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
    let line = rate.lock().ok().and_then(|mut rate| {
        let now = Instant::now();
        rate.add(kind, now - start, now)
    });
    if let Some(mut line) = line {
        line.push_str(&phases(&gpu::take_phases()));
        line.push_str(&batches(&gpu::take_flushes()));
        line.push_str(&super::batch_times::line(&gpu::take_batch_times()));
        let (times, repeats) = (gpu::take_gfx10_times(), gpu::take_gfx10_textures());
        line.push_str(&super::gfx10_times::line(&times, &repeats));
        line.push_str(&gpu::watch_check_lines());
        line.push_str(&new_targets(&gpu::take_new_targets()));
        line.push_str(&draw_buffers(&gpu::take_draw_buffers()));
        line.push_str(&stream_copies(&gpu::take_stream_copies()));
        line.push_str(&audio(&os::AudioUse::take()));
        for measured in gpu::take_measures() {
            line.push_str(&format!("lift progress measured {measured}\n"));
        }
        // One write, so another writer of the log cannot land inside the line.
        let _ = std::io::stderr().write_all(line.as_bytes());
    }
    result
}

#[cfg(test)]
#[path = "tests/graphics_rate.rs"]
mod tests;
