//! One bounded Mac recorder window. The device already owns the pass exclusively.
//! No file work in the window; only owned scalar observations reach the writer.
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::RenderDevice;
use super::pass::Pass;

#[path = "recorder_map_events.rs"]
mod events;
use events::Ready;
#[path = "recorder_resources.rs"]
mod resources;

struct Window {
    origin: Instant,
    first: u64,
    end: u64,
    rows: usize,
    counts: bool,
    path: PathBuf,
}

impl Window {
    fn parse(setting: &str) -> Option<Self> {
        let mut fields = setting.splitn(4, ':');
        let delay = fields.next()?.parse::<u16>().ok()?;
        let seconds = fields.next()?.parse::<u8>().ok()?;
        let mib = fields.next()?.parse::<u8>().ok()?;
        let path = PathBuf::from(fields.next()?);
        if seconds == 0 || mib == 0 || !path.is_absolute() {
            return None;
        }
        let first = u64::from(delay) * 1_000_000_000;
        Some(Self {
            origin: Instant::now(),
            first,
            end: first + u64::from(seconds) * 1_000_000_000,
            rows: (usize::from(mib) << 20) / size_of::<Row>(),
            counts: false,
            path,
        })
    }

    fn now(&self) -> u64 {
        self.origin.elapsed().as_nanos() as u64
    }

    fn ready(&self, now: u64) -> u64 {
        if now < self.first { 0 } else { now }
    }
}

fn window() -> Option<&'static Window> {
    static REQUEST: OnceLock<Option<Window>> = OnceLock::new();
    REQUEST.get_or_init(resources::settings).as_ref()
}

// Replacing an image at an address starts a new lifetime even if Vulkan reuses its handle.
pub(super) fn generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    window().map_or(0, |_| NEXT.fetch_add(1, Ordering::Relaxed))
}

#[inline]
pub(super) fn stamp(pass: &Pass) -> u64 {
    pass.1.as_ref().map_or(0, |map| map.now())
}

struct Row(char, u32, u32, [u64; 10]);

pub(super) struct Map {
    origin: Instant,
    rows: Vec<Row>,
    limit: usize,
    lost: u64,
    batch: u32,
    pass: u32,
    job: [u64; 3],
    entered: u64,
    counts: Option<Box<resources::Counts>>,
}

impl Map {
    fn new(window: &Window) -> Option<Self> {
        let mut rows = Vec::new();
        rows.try_reserve_exact(window.rows).ok()?;
        Some(Self {
            origin: window.origin,
            rows,
            limit: window.rows,
            lost: 0,
            batch: 0,
            pass: 0,
            job: [0; 3],
            entered: 0,
            counts: window.counts.then(Box::default),
        })
    }

    pub(super) fn now(&self) -> u64 {
        self.origin.elapsed().as_nanos() as u64
    }

    fn push<const N: usize>(&mut self, kind: char, fields: [u64; N]) {
        if self.rows.len() == self.limit {
            self.lost += 1;
            return;
        }
        let mut data = [0; 10];
        data[..N].copy_from_slice(&fields);
        self.rows.push(Row(kind, self.batch, self.pass, data));
    }

    fn sync(&mut self) {
        let before = self.now();
        let unix = SystemTime::now().duration_since(UNIX_EPOCH);
        let after = self.now();
        self.push(
            'S',
            [before, unix.map_or(0, |d| d.as_nanos() as u64), after],
        );
    }

    fn end_job(&mut self, ok: bool, end: u64) -> bool {
        let now = self.now();
        if let Some(counts) = &mut self.counts {
            counts.finish(ok && now < end);
        }
        if !ok {
            let [ready, taken, producer] = self.job;
            self.push('X', [ready, taken, self.entered, now, producer]);
        }
        self.job = [0; 3];
        self.entered = 0;
        now >= end
    }
}

static CLAIMED: AtomicBool = AtomicBool::new(false);
static FINISHED: AtomicBool = AtomicBool::new(false);

impl RenderDevice {
    /// Immediately before push_frame, not evidence that the job was consumed.
    #[inline]
    pub(crate) fn recorder_ready() -> Option<Ready> {
        let window = window()?;
        if FINISHED.load(Ordering::Relaxed) {
            return None;
        }
        Ready::new(window.ready(window.now()))
    }

    pub(crate) fn recorder_start(&mut self, job: [u64; 3]) {
        let Some(window) = window() else { return };
        let entered = window.now();
        let slot = &mut self.batch.pass.1;
        if slot.is_none() && !CLAIMED.swap(true, Ordering::Relaxed) {
            if entered >= window.end {
                FINISHED.store(true, Ordering::Relaxed);
                eprintln!("recorder map: no job entered during the requested window");
                return;
            }
            *slot = Map::new(window).map(Box::new);
            if slot.is_none() {
                FINISHED.store(true, Ordering::Relaxed);
                eprintln!("recorder map: cannot reserve {} rows", window.rows);
            }
        }
        if let Some(map) = slot {
            map.entered = entered;
            map.job = job;
        }
    }

    /// Publish once after the last observed job, outside the device guard.
    pub(crate) fn recorder_end(&mut self, ok: bool) -> Option<impl FnOnce() + use<>> {
        let window = window()?;
        let slot = &mut self.batch.pass.1;
        let map = slot.as_mut()?;
        if !map.end_job(ok, window.end) {
            return None;
        }
        FINISHED.store(true, Ordering::Relaxed);
        map.sync();
        let finished = slot.take()?;
        Some(move || {
            let writer = std::thread::Builder::new().name("recorder-map".into());
            if let Err(error) = writer.spawn(move || finished.publish(&window.path)) {
                eprintln!("recorder map writer: {error}");
            }
        })
    }
}

#[cfg(test)]
#[path = "tests/recorder_map.rs"]
mod tests;
