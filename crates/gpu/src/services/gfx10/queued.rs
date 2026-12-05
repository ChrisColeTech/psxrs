//! Buffers on the command thread (docs/12 F1). When the host has a command thread and the os
//! has attached the display and memory, a submit queues its buffer and returns, and the frame's
//! end (`sceAgcSuspendPoint`) queues the state's reset and holds the guest while more than
//! `AHEAD` frames are ahead. Flips and safe-buffer waits then run on that thread, inside their
//! buffer. A call made on the thread itself runs at once. Without either, buffers run at the
//! call, as before.

use std::sync::Arc;

use os::{AgcDisplay, AgcQueue, CommandBuffer, GuestAccess, RegistryError};

use super::Gfx10Queue;
use crate::services::command_thread::CommandThread;
use crate::services::gfx10_times::{self, Part};

/// Frames the guest may be ahead of the command thread.
const AHEAD: usize = 1;

/// The display and memory a queued buffer uses.
pub(super) type Attached = (Arc<dyn AgcDisplay + Send + Sync>, Arc<dyn GuestAccess>);

fn poisoned() -> RegistryError {
    RegistryError::new(
        crate::constants::HOST,
        "gfx10 queue",
        "the lock is poisoned",
    )
}

impl Gfx10Queue {
    /// The command thread and what queued buffers use, when work is to be queued: the host has
    /// a thread, the caller isn't it, and the os attached the display and memory.
    fn queued(&self) -> Result<Option<(&CommandThread, Attached)>, RegistryError> {
        let Some(source) = self.core.source.as_deref() else {
            return Ok(None);
        };
        let Some(thread) = source.commands()? else {
            return Ok(None);
        };
        if thread.on_thread() {
            return Ok(None);
        }
        let attached = self.attached.lock().map_err(|_| poisoned())?;
        Ok(attached.clone().map(|attached| (thread, attached)))
    }
}

impl AgcQueue for Gfx10Queue {
    fn attach(&self, display: Arc<dyn AgcDisplay + Send + Sync>, memory: Arc<dyn GuestAccess>) {
        if let Ok(mut attached) = self.attached.lock() {
            *attached = Some((display, memory));
        }
    }

    fn submit(
        &self,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        guest: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let core = Arc::clone(&self.core);
        if let Some((thread, (shown, memory))) = self.queued()? {
            return thread.push(Box::new(move || {
                gfx10_times::timed(Part::Buffers, || core.execute(buffer, &*shown, &*memory))
            }));
        }
        gfx10_times::timed(Part::Buffers, || core.execute(buffer, display, guest))
    }

    /// A compute buffer: queued or run at the call as a graphics one is, so it runs in order
    /// with them.
    fn submit_compute(
        &self,
        queue: u32,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        guest: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let core = Arc::clone(&self.core);
        if let Some((thread, (shown, memory))) = self.queued()? {
            return thread.push(Box::new(move || {
                gfx10_times::timed(Part::Buffers, || {
                    core.execute_compute(queue, buffer, &*shown, &*memory)
                })
            }));
        }
        let run = || core.execute_compute(queue, buffer, display, guest);
        gfx10_times::timed(Part::Buffers, run)
    }

    /// The frame's end resets the state after its buffers; a queued one holds the guest while
    /// more than `AHEAD` frames are ahead.
    fn frame_done(&self) -> Result<(), RegistryError> {
        let core = Arc::clone(&self.core);
        let Some((thread, _)) = self.queued()? else {
            *core.lock()? = None;
            return Ok(());
        };
        thread.push_frame(Box::new(move || {
            *core.lock()? = None;
            Ok(())
        }))?;
        thread.wait_ahead(AHEAD)
    }
}
