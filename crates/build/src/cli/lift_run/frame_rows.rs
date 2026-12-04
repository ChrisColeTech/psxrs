//! `PSXRS_LIFT_FRAMES=<csv path>`: one row per counted guest flip, so a run's frame times can be
//! read frame by frame (median, 95th and 99th percentiles, long frames, stalls) instead of from
//! `PSXRS_LIFT_PROGRESS`'s ten-second summaries. Each row has the flip's end (ms since the first
//! graphics call), the time since the previous flip, the flip's own time (the present), and the
//! submits counted since the previous flip with their time. Then what the renderer spent since
//! the previous row (`gpu::frame_parts`): its reads, programs (PS4, with their compiles),
//! pipelines, batch sends, batch waits and lock waits in ms, and how many shader modules were
//! translated and Vulkan pipelines created, which tells first-use work apart. Then each kind of
//! draw read (`gpu::READ_KINDS`): its ms and bytes, and the watch's looks in ms. Independent of
//! `PSXRS_LIFT_PROGRESS`: a run can have its rows without the detailed timers.

use std::io::Write;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use super::graphics_rate::{self, Kind};
use crate::constants::frames::{ENV, HEADER, START};

static ROWS: LazyLock<Option<Mutex<Rows<std::fs::File>>>> = LazyLock::new(|| {
    let path = std::env::var_os(ENV)?;
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let unix = unix.map_or(0, |since| since.as_millis());
    let opened =
        std::fs::File::create(&path).and_then(|file| Rows::new(file, Instant::now(), unix));
    match opened {
        Ok(rows) => Some(Mutex::new(rows)),
        Err(error) => {
            // The run goes on without rows; the log says why there are none.
            eprintln!("{ENV}: {}: {error}", path.to_string_lossy());
            None
        }
    }
});

pub(super) struct Rows<W: Write> {
    out: W,
    start: Instant,
    flipped: Option<Instant>,
    submits: u32,
    submitting: Duration,
    /// The renderer's totals at the last row (`gpu::frame_parts`).
    parts: gpu::FrameParts,
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1e3
}

impl<W: Write> Rows<W> {
    /// `unix_ms`: the wall-clock time of `start`, in Unix milliseconds.
    pub(super) fn new(mut out: W, start: Instant, unix_ms: u128) -> std::io::Result<Self> {
        out.write_all(format!("{START}{unix_ms}\n{HEADER}").as_bytes())?;
        Ok(Self {
            out,
            start,
            flipped: None,
            submits: 0,
            submitting: Duration::ZERO,
            parts: gpu::FrameParts::default(),
        })
    }

    /// Adds one that took `took` and ended at `now`; a flip writes its row, with what the
    /// renderer spent since the last row (`parts` is its totals now).
    pub(super) fn add(
        &mut self,
        kind: Kind,
        took: Duration,
        now: Instant,
        parts: gpu::FrameParts,
    ) -> std::io::Result<()> {
        if matches!(kind, Kind::Submit) {
            self.submits += 1;
            self.submitting += took;
            return Ok(());
        }
        let interval = self.flipped.replace(now).map(|last| now - last);
        let interval = interval.map_or_else(String::new, |time| format!("{:.3}", ms(time)));
        let spent = parts.since(&self.parts);
        self.parts = parts;
        let mut kinds = String::new();
        for (index, (time, bytes)) in spent.read_kinds.iter().enumerate() {
            kinds.push_str(&format!(",{:.3}", ms(*time)));
            // The last kind is the watch's looks, which read no bytes.
            if index + 1 < spent.read_kinds.len() {
                kinds.push_str(&format!(",{bytes}"));
            }
        }
        let row = format!(
            "{:.3},{interval},{:.3},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{}{kinds}\n",
            ms(now.saturating_duration_since(self.start)),
            ms(took),
            self.submits,
            ms(self.submitting),
            ms(spent.reads),
            ms(spent.programs),
            ms(spent.pipelines),
            ms(spent.batches),
            ms(spent.batch_waits),
            ms(spent.waits),
            spent.modules,
            spent.pipelines_made,
        );
        (self.submits, self.submitting) = (0, Duration::ZERO);
        // One write a row, so a run that ends abruptly loses at most the row being written.
        self.out.write_all(row.as_bytes())
    }

    #[cfg(test)]
    pub(super) fn into_inner(self) -> W {
        self.out
    }
}

/// Does `work` and counts it (`graphics_rate`), also writing the frame rows when the switch is
/// set.
pub(super) fn measure<T>(kind: Kind, work: impl FnOnce() -> T) -> T {
    measure_when(kind, work, |_| true)
}

/// As `graphics_rate::measure_when`, also writing the frame rows when the switch is set.
pub(super) fn measure_when<T>(
    kind: Kind,
    work: impl FnOnce() -> T,
    counted: impl Fn(&T) -> bool,
) -> T {
    let Some(rows) = ROWS.as_ref() else {
        return graphics_rate::measure_when(kind, work, counted);
    };
    let start = Instant::now();
    let result = graphics_rate::measure_when(kind, work, &counted);
    if counted(&result)
        && let Ok(mut rows) = rows.lock()
    {
        let now = Instant::now();
        if let Err(error) = rows.add(kind, now - start, now, gpu::frame_parts()) {
            eprintln!("{ENV}: row not written: {error}");
        }
    }
    result
}

#[cfg(test)]
#[path = "tests/frame_rows.rs"]
mod tests;
