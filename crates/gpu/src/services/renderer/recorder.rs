//! The recorder (docs/12 F4): the device's side of the renderer on a thread of its own. The
//! interpreter (the command thread) turns packets into draw requests; a bounded queue hands
//! them here, where they are recorded, and batches are sent and retired, in order.
//!
//! **What the interpreter asks of the device while draws are queued:**
//! - targets and stencil planes, including queued draws, so later draws resolve their images.
//! - kept textures; an upload not kept yet may be read again, which is slower, not wrong.
//! - anything that needs the device as it stands (gfx10 draws, present, read-backs): the queue
//!   is drained first (`device`).
//!
//! `send` returns a queue-and-device completion proof; `finish` waits. Recorded requests
//! return to the interpreter's pool; the first failure is retained for the next call.

use std::sync::{Arc, Mutex, MutexGuard};

use super::request::{Bound, DrawRequest};
use super::stencil_planes::DrawnTargets;
use crate::model::Error;
use crate::services::command_thread::CommandThread;
use crate::services::completion::Done;
use crate::services::flushes::Flush;
use crate::services::measured::draw_path::{self, Part};
use crate::services::platform::{
    HostSpans, KeptIndex, PipelineBank, RenderDevice, TableImageIndex,
};
#[path = "recorder_sent.rs"]
mod sent;
use sent::Sent;
#[path = "recorder_asks.rs"]
mod asks;
#[path = "recorder_stored.rs"]
mod stored;

/// Draws that may wait to be recorded: about two of Neptunia's frames.
const QUEUED_DRAWS: usize = 640;

type Shared<T> = Arc<Mutex<T>>;

/// One handle per thread that queues: the command thread's, and the binding thread's
/// (`for_binds`, `docs/waves/FLWIN-BIND.md`); both share everything but `binds`.
#[derive(Clone)]
pub(crate) struct Recorder {
    thread: Arc<CommandThread>,
    device: Shared<RenderDevice>,
    returned: Shared<Vec<DrawRequest>>,
    pub host_spans: Arc<HostSpans>,
    /// The targets of every draw so far and their stencil planes, noted before it is recorded.
    targets: Shared<DrawnTargets>,
    textures: KeptIndex,
    /// The kept tables' images, looked up as `textures` are (`TableImageIndex`).
    table_images: TableImageIndex,
    robust: bool,
    pipelines: Arc<PipelineBank>, // asked for each queued draw's pipeline (`pipeline_bank.rs`)
    /// The binding threads, first stage first, ended before this handle queues anything;
    /// none on their own handle.
    binds: Vec<Arc<CommandThread>>,
}

fn poisoned() -> Error {
    Error::Driver("the recorder's lock is poisoned".into())
}

fn locked<T>(shared: &Mutex<T>) -> Result<MutexGuard<'_, T>, Error> {
    draw_path::timed(Part::RecorderLock, || shared.lock()).map_err(|_| poisoned())
}

impl Recorder {
    pub fn new(device: RenderDevice) -> Result<Self, Error> {
        Ok(Self {
            thread: Arc::new(CommandThread::new()?),
            robust: device.robust_buffers(),
            host_spans: Arc::new(device.host_spans()),
            textures: device.texture_index(),
            table_images: device.table_images(),
            pipelines: device.pipelines(),
            device: Arc::new(Mutex::new(device)),
            returned: Arc::default(),
            targets: Arc::default(),
            binds: Vec::new(),
        })
    }

    /// Queues a PS4 draw, whose request goes back to the pool once recorded; the caller waits
    /// while too many are queued.
    pub fn record(&mut self, request: DrawRequest) -> Result<(), Error> {
        let returned = Arc::clone(&self.returned);
        self.queue(request, move |device, request| {
            let kept = |it| {
                if let Ok(mut returned) = returned.lock() {
                    returned.push(it);
                }
            };
            crate::services::measured::draw(request, |it| device.record_overlapped(it), kept)
        })
    }

    /// Queues a PS5 draw that neither tests nor clears HTILE (`gfx10.rs`).
    pub fn record_gfx10(&mut self, request: DrawRequest) -> Result<(), Error> {
        self.queue(request, |device, request| device.record(&request))
    }

    fn queue(
        &mut self,
        mut request: DrawRequest,
        record: impl FnOnce(&mut RenderDevice, DrawRequest) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        self.quiet()?;
        let _queue = draw_path::scope(Part::RecorderQueue);
        let feedback = own_targets(&request);
        request.feedback = feedback;
        self.note_targets(&request);
        self.pipelines.ask_for(&request);
        let device = Arc::clone(&self.device);
        #[cfg(target_os = "macos")]
        let ready = RenderDevice::recorder_ready();
        self.thread.push_frame(Box::new(move || {
            #[cfg(target_os = "macos")]
            let taken = ready.map(|ready| ready.taken());
            let mut device = locked(&device).map_err(|error| error.into_registry("record"))?;
            #[cfg(target_os = "macos")]
            if let Some(taken) = taken {
                device.recorder_start(taken);
            }
            let result = record(&mut device, request);
            #[cfg(target_os = "macos")]
            if taken.is_some() {
                let publish = device.recorder_end(result.is_ok());
                drop(device);
                if let Some(publish) = publish {
                    publish();
                }
            }
            result.map_err(|error| error.into_registry("record"))
        }))?;
        Ok(draw_path::timed(Part::RecorderAhead, || {
            self.thread.wait_ahead(QUEUED_DRAWS)
        })?)
    }

    /// Every draw so far is done.
    pub fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.quiet()?;
        let device = Arc::clone(&self.device);
        self.thread.push(Box::new(move || {
            let mut device = locked(&device).map_err(|error| error.into_registry("finish"))?;
            device
                .finish(why)
                .map_err(|error| error.into_registry("finish"))
        }))?;
        Ok(self.thread.drain()?)
    }

    /// Sends the draws so far; their `Done` waits for the queue to send them, then for them.
    pub fn send(&self, why: Flush) -> Result<Option<Done>, Error> {
        self.quiet()?;
        let sent = Arc::new(Sent {
            thread: Arc::clone(&self.thread),
            done: Mutex::new(None),
        });
        let (device, answer) = (Arc::clone(&self.device), Arc::clone(&sent));
        self.thread.push(Box::new(move || {
            let mut device = locked(&device).map_err(|error| error.into_registry("send"))?;
            let done = device
                .send(why)
                .map_err(|error| error.into_registry("send"))?;
            if let Ok(mut held) = answer.done.lock() {
                *held = Some(done);
            }
            Ok(())
        }))?;
        Ok(Some(Done::new(sent, 0)))
    }

    /// The device as it stands, every queued draw recorded: for what needs it now.
    pub fn device(&self) -> Result<MutexGuard<'_, RenderDevice>, Error> {
        self.quiet()?;
        draw_path::timed(Part::RecorderDrain, || self.thread.drain())?;
        locked(&self.device)
    }
}

/// The targets a draw samples while it draws into them: each is copied before the draw, and
/// the copy is what it samples (`render/parts.rs`), so the draw reads what was there.
fn own_targets(request: &DrawRequest) -> Vec<u64> {
    let written: Vec<u64> = request.written_targets().collect();
    let stages = [Some(&request.vertex), request.pixel.as_ref()];
    let bound = stages.into_iter().flatten().flat_map(|stage| &stage.bound);
    let sampled = bound.filter_map(|(_, bound)| match bound {
        Bound::Target(address, _) => Some(*address),
        _ => None,
    });
    sampled.filter(|at| written.contains(at)).collect()
}

#[cfg(test)]
#[path = "tests/recorder.rs"]
mod tests;
