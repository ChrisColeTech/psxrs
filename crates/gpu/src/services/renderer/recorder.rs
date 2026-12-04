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
use crate::services::completion::{Completion, Done};
use crate::services::flushes::Flush;
use crate::services::platform::RenderDevice;

/// Draws that may wait to be recorded: about two of Neptunia's frames.
const QUEUED_DRAWS: usize = 640;

type Shared<T> = Arc<Mutex<T>>;

pub(crate) struct Recorder {
    thread: Arc<CommandThread>,
    device: Shared<RenderDevice>,
    returned: Shared<Vec<DrawRequest>>,
    /// The targets of draws queued so far; the device's own are added to them.
    targets: HashSet<u64>,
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
            device: Arc::new(Mutex::new(device)),
            returned: Arc::default(),
            targets: HashSet::new(),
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
        request: DrawRequest,
        record: impl FnOnce(&mut RenderDevice, DrawRequest) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        refused(&request)?;
        let addresses = request.color.iter().map(|it| it.address);
        self.targets
            .extend(addresses.chain(request.depth.iter().map(|it| it.target.address)));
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

    pub fn has_target(&self, address: u64) -> bool {
        self.targets.contains(&address) || self.device.lock().is_ok_and(|it| it.has_target(address))
    }

    pub fn kept_texture(&self, key: &TextureKey) -> Option<KeptTexture> {
        self.device.lock().ok()?.kept_texture(key)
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

/// The device's refusal of a draw that samples a target it draws into
/// (`platform/render/record.rs`, `check`), made here before it is queued: a refused draw stops
/// its submit at the draw, and nothing after it runs.
fn refused(request: &DrawRequest) -> Result<(), Error> {
    let drawn_into = [request.color, request.depth.map(|depth| depth.target)];
    let stages = [Some(&request.vertex), request.pixel.as_ref()];
    let bound = stages.into_iter().flatten().flat_map(|stage| &stage.bound);
    let sampled = bound.filter_map(|(_, bound)| match bound {
        Bound::Target(address, _) => Some(*address),
        _ => None,
    });
    for address in sampled {
        if drawn_into.iter().flatten().any(|it| it.address == address) {
            return Err(Error::Unsupported(format!(
                "a draw that samples its own target at {address:#x}"
            )));
        }
    }
    Ok(())
}

/// A batch sent through the queue: its own `Done` once the queue has sent it.
struct Sent {
    thread: Arc<CommandThread>,
    done: Mutex<Option<Option<Done>>>,
}

impl Completion for Sent {
    fn wait(&self, _: u64) -> Result<(), Error> {
        let sent = || {
            self.done
                .lock()
                .map(|it| it.clone())
                .map_err(|_| poisoned())
        };
        let done = match sent()? {
            Some(done) => done,
            None => {
                // Not sent yet: what was queued before it, and it, are sent by the end of
                // the queue. A failure or a stop there is this batch's.
                self.thread.drain()?;
                sent()?.ok_or_else(|| Error::Driver("a queued batch was never sent".into()))?
            }
        };
        done.map_or(Ok(()), |done| done.wait())
    }
}

#[cfg(test)]
#[path = "tests/recorder.rs"]
mod tests;
