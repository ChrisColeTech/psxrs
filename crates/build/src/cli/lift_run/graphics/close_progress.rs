//! An independent, bounded sampler for a single lift's outer command queue and close.
//! Only the sampler does I/O; no diagnostic reader holds Graphics or calls into the GPU.
use super::{Arc, Graphics, RegistryError};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[repr(u8)]
pub(crate) enum Stage {
    Spawning,
    Worker,
    StopCallback,
    CallbackReturned,
    Publishing,
    Published,
    QueueStop,
    NoThread,
    QueueReturned,
    Host,
    NoHost,
    HostReturned,
    Success,
    Failure,
    Joined,
    SpawnError,
    PublishError,
    HostError,
}

#[derive(Default)]
struct Signals {
    command: Arc<[AtomicU64; 4]>,
    close: AtomicU64,
    host: AtomicU64,
}

#[derive(Clone, Default)]
pub(crate) struct Progress(Option<Arc<Signals>>);

impl Progress {
    #[cfg(test)]
    pub(crate) fn fixture(graphics: &mut Graphics) -> Self {
        let progress = Self(Some(Arc::default()));
        graphics.queue.progress = progress.clone();
        progress
    }

    #[cfg(test)]
    pub(crate) fn reached(&self, stage: Stage) -> bool {
        self.0
            .as_ref()
            .is_some_and(|s| s.close.load(Relaxed) & (1 << stage as u8) != 0)
    }

    pub(super) fn start() -> Self {
        if !cfg!(target_os = "macos") {
            return Self::default();
        }
        Self::at(std::env::var_os("PSXRS_DIAG_CLOSE_PROGRESS").map(PathBuf::from))
    }

    fn at(path: Option<PathBuf>) -> Self {
        let Some(path) = path.filter(|p| p.is_absolute()) else {
            return Self::default();
        };
        let signals = Arc::new(Signals::default());
        let reader = Arc::clone(&signals);
        let start = Instant::now();
        let writer = std::thread::Builder::new().name("close-progress".into());
        let launched = writer.spawn(move || {
            let write = || {
                let file = std::fs::File::create_new(&path)?;
                // 900 s at 10 Hz covers the diagnostic route plus cleanup.
                publish(file, &reader, start, 9000, || {
                    std::thread::sleep(Duration::from_millis(100));
                    Arc::strong_count(&reader) > 1
                })
            };
            if let Err(error) = write() {
                eprintln!("close progress {}: {error}", path.display());
            }
        });
        Self(launched.ok().map(|_| signals))
    }

    pub(crate) fn mark(&self, stage: Stage) {
        if let Some(signals) = &self.0 {
            signals.close.fetch_or(1 << stage as u8, Relaxed);
        }
    }

    pub(super) fn command(&self) -> Result<gpu::CommandThread, RegistryError> {
        match &self.0 {
            Some(s) => gpu::CommandThread::with_close_progress(Arc::clone(&s.command)),
            None => gpu::CommandThread::new(),
        }
    }
}

fn publish(
    mut out: impl Write,
    signals: &Signals,
    start: Instant,
    limit: usize,
    mut more: impl FnMut() -> bool,
) -> io::Result<()> {
    writeln!(out, "close-progress-v1 us pid={}", std::process::id())?;
    for index in 0..limit {
        let before = start.elapsed().as_micros();
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |v| v.as_micros());
        let command = signals.command.each_ref().map(|word| word.load(Relaxed));
        let close = signals.close.load(Relaxed);
        let host = signals.host.load(Relaxed);
        let after = start.elapsed().as_micros();
        let row = format!("{index} {before} {unix} {after} {command:?} {close} {host}\n");
        out.write_all(row.as_bytes())?;
        if close & (1 << Stage::Joined as u8) != 0 {
            return writeln!(out, "end joined");
        }
        if index + 1 < limit && !more() {
            return writeln!(out, "end released");
        }
    }
    writeln!(out, "end saturated")
}

impl Graphics {
    pub(crate) fn close_progress(&self) -> &Progress {
        &self.queue.progress
    }

    /// Called off the window thread; HWND stays live until this returns successfully. The
    /// registry must see the stop before either a device lookup or a queue waiter can be
    /// answered closed: that answer alone can make main send DONE. Never hold `closing`
    /// across the stop callback or queue join: a running job can ask for the device.
    pub fn close_window(&self) -> Result<(), String> {
        let progress = self.close_progress();
        progress.mark(Stage::StopCallback);
        self.close_stop.close();
        progress.mark(Stage::CallbackReturned);
        progress.mark(Stage::Publishing);
        *self.closing.lock().map_err(|e| {
            progress.mark(Stage::PublishError);
            e.to_string()
        })? = true;
        progress.mark(Stage::Published);
        self.queue.stop();
        if let Some(Ok(host)) = self.host.get() {
            progress.mark(Stage::Host);
            let bits = progress.0.as_ref().map(|s| &s.host);
            let closed = host.close_window_observed(bits);
            progress.mark(Stage::HostReturned);
            closed.map_err(|error| {
                progress.mark(Stage::HostError);
                error.to_string()
            })?;
        } else {
            progress.mark(Stage::NoHost);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/close_progress.rs"]
mod tests;
