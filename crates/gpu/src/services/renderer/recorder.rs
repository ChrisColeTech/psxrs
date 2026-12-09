//! The recorder (docs/12 F4): the device's side of the renderer on a thread of its own. The
//! interpreter (the command thread) turns packets into draw requests; a bounded queue hands
//! them here, where they are recorded, and batches are sent and retired, in order.
//!
//! **What the interpreter asks of the device while draws are queued:**
//! - whether an address is a target. The targets of queued draws count at once, so a later
//!   draw that samples one reads the image, as it would have.
//! - the kept textures. A queued draw's upload may not be kept yet; the interpreter then reads
//!   the texture again, which is slower, not wrong.
//! - anything that needs the device as it stands (gfx10 draws, present, read-backs): the queue
//!   is drained first (`device`).
//!
//! `finish` waits for its batch. `send` returns at once with a `Done` that waits first for
//! the queue to reach its batch, then for the batch itself. A recorded request goes back to
//! the interpreter's pool (`returned`). The first failure is kept and answered by the next
//! call, as on the command thread.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};

use super::request::{Bound, DrawRequest, KeptTexture, TextureKey};
use crate::model::Error;
use crate::services::command_thread::CommandThread;
use crate::services::completion::Done;
use crate::services::flushes::Flush;
use crate::services::platform::{HostSpans, KeptIndex, RenderDevice, TableImageIndex};
#[path = "recorder_sent.rs"]
mod sent;
use sent::Sent;

/// Draws that may wait to be recorded: about two of Neptunia's frames.
const QUEUED_DRAWS: usize = 640;

type Shared<T> = Arc<Mutex<T>>;

pub(crate) struct Recorder {
    thread: Arc<CommandThread>,
    device: Shared<RenderDevice>,
    returned: Shared<Vec<DrawRequest>>,
    pub host_spans: HostSpans,
    /// The targets of every draw so far, noted before it is recorded.
    targets: HashSet<u64>,
    textures: KeptIndex,
    /// The kept tables' images, looked up as `textures` are (`TableImageIndex`).
    table_images: TableImageIndex,
    robust: bool,
}

fn poisoned() -> Error {
    Error::Driver("the recorder's lock is poisoned".into())
}

fn locked<T>(shared: &Mutex<T>) -> Result<MutexGuard<'_, T>, Error> {
    shared.lock().map_err(|_| poisoned())
}

impl Recorder {
    pub fn new(device: RenderDevice) -> Result<Self, Error> {
        Ok(Self {
            thread: Arc::new(CommandThread::new()?),
            robust: device.robust_buffers(),
            textures: device.texture_index(),
            table_images: device.table_images(),
            device: Arc::new(Mutex::new(device)),
            returned: Arc::default(),
            targets: HashSet::new(),
            host_spans: HostSpans::new(),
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

    /// Draws a request whose pixel program stores texels to an image, now: the draws queued
    /// before it are drained, it runs to its end, and its image is read back so the caller can
    /// write guest memory (`execution.rs`). Its request is not pooled: a stored draw is rare,
    /// and the answer's texels are the caller's.
    pub fn record_stored(
        &mut self,
        mut request: DrawRequest,
    ) -> Result<Vec<crate::services::renderer::request::StoredBack>, Error> {
        request.feedback = own_targets(&request);
        self.note_targets(&request);
        self.device()?.record_stored(&request)
    }

    fn queue(
        &mut self,
        mut request: DrawRequest,
        record: impl FnOnce(&mut RenderDevice, DrawRequest) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        let feedback = own_targets(&request);
        request.feedback = feedback;
        self.note_targets(&request);
        let device = Arc::clone(&self.device);
        self.thread.push_frame(Box::new(move || {
            let mut device = locked(&device).map_err(|error| error.into_registry("record"))?;
            record(&mut device, request).map_err(|error| error.into_registry("record"))
        }))?;
        Ok(self.thread.wait_ahead(QUEUED_DRAWS)?)
    }

    /// The requests recorded since the last call, for the pool to use again.
    pub fn returned(&self) -> Vec<DrawRequest> {
        self.returned
            .lock()
            .map(|mut it| std::mem::take(&mut *it))
            .unwrap_or_default()
    }

    /// Without the device's lock: every target is made by a draw, and every draw's targets
    /// are noted here before it is recorded (`note_targets`).
    pub fn has_target(&self, address: u64) -> bool {
        self.targets.contains(&address)
    }

    /// The targets a draw recorded outside the queue makes (`gfx10.rs`, HTILE draws).
    pub fn note_targets(&mut self, request: &DrawRequest) {
        let addresses = request.drawn_into().map(|it| it.address);
        self.targets.extend(addresses);
    }

    /// Without the device's lock: the cache's own (`KeptIndex`).
    pub fn kept_texture(&self, key: &TextureKey) -> Option<KeptTexture> {
        self.textures.kept(key)
    }

    pub fn table_images(&self) -> &TableImageIndex {
        &self.table_images
    }

    pub fn robust_buffers(&self) -> bool {
        self.robust
    }

    /// Every draw so far is done.
    pub fn finish(&mut self, why: Flush) -> Result<(), Error> {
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
    pub fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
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
        self.thread.drain()?;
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
