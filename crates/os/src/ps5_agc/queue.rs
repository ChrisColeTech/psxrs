//! The boundary between libSceAgcDriver and the GPU stack, for the PS5's graphics queue. It is
//! apart from `GraphicsHost`, whose submit takes PS4 (gfx7) buffers: a buffer is gfx10 because
//! it came through `AgcQueue`, never because of what is in it.
//!
//! A flip and a wait for a safe buffer are packets, so they happen in the middle of a buffer.
//! The queue asks `AgcDisplay` for them when it reaches them. `Display` is that on the VideoOut
//! port.
//!
//! - **A buffer is safe to render to when no flip of it is queued.** A flip copies the picture
//!   when it is submitted (`GraphicsHost::present`), so drawing into the buffer afterwards
//!   cannot change what is shown. reference-matched: rps5e `videoout/mod.rs:601-611`
//!   (`is_flip_done`); AnyPS5 `VideoOutDriver.cpp:180-206` waits for the flips of the buffer
//!   that were reserved when the wait was captured.
//! - **A flip waits for room in the flip queue** (AnyPS5 `WaitForFlipRoom`, for up to 60 s).
//!   Here both waits have a limit, and then stop by name.
//! - Only flip mode 1 (at the vertical blank), which the title uses, is taken.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::startup_blocking::step;
use crate::video_out_constants::{BUFFERS, FLIP_QUEUE_FULL, HANDLE};
use crate::video_out_port::State;
use crate::{CommandBuffer, GuestAccess, RegistryError};

/// What the packets of a graphics buffer ask of the display.
pub trait AgcDisplay {
    /// The registered display buffers: each one's index and address.
    fn buffers(&self) -> Result<Vec<(usize, u64)>, RegistryError>;

    /// Blocks until the buffer may be rendered to.
    fn wait_safe(&self, port: u32, buffer: u32) -> Result<(), RegistryError>;

    /// Flips to the buffer, now.
    fn flip(&self, port: u32, buffer: u32, mode: u32, argument: i64) -> Result<(), RegistryError>;
}

/// The PS5's graphics queue.
pub trait AgcQueue: Send + Sync {
    /// The display and memory every later buffer uses, for a queue that runs its buffers after
    /// `submit` returns (docs/12 F1): their callbacks may then come from the queue's own
    /// thread. The default keeps using what each `submit` is given.
    fn attach(&self, _display: Arc<dyn AgcDisplay + Send + Sync>, _memory: Arc<dyn GuestAccess>) {}

    /// Runs a graphics command buffer. It has run to its end when this returns.
    fn submit(
        &self,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        memory: &dyn GuestAccess,
    ) -> Result<(), RegistryError>;

    /// Ends the frame (`sceAgcSuspendPoint`) once the submitted buffers have run: the next
    /// buffer starts from the queue's first state.
    fn frame_done(&self) -> Result<(), RegistryError>;

    /// Runs a compute command buffer on compute queue `queue` (`0x20` to `0x58`). A queue with
    /// no compute refuses by name.
    fn submit_compute(
        &self,
        queue: u32,
        buffer: CommandBuffer,
        _display: &dyn AgcDisplay,
        _memory: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let detail = format!(
            "compute queue {queue:#x}: {} bytes at {:#x}; this GPU stack has no compute queue",
            buffer.bytes, buffer.address
        );
        Err(refuse("sceAgcDriverSubmitAcb", detail))
    }
}

const WAIT: &str = "the wait until a buffer is safe to render to";
const FLIP: &str = "the flip packet";
const LIMIT: Duration = Duration::from_secs(5);
const VSYNC: u32 = 1;

pub(super) struct Display(pub(super) State);

fn refuse(name: &'static str, detail: String) -> RegistryError {
    RegistryError::new("Unimplemented", name, detail)
}

impl Display {
    /// The index of a registered buffer of the port.
    fn index(&self, name: &'static str, port: u32, buffer: u32) -> Result<i32, RegistryError> {
        let slot = buffer as usize;
        let known = u64::from(port) == HANDLE && slot < BUFFERS;
        if !known || self.0.port()?.surface(slot).is_none() {
            let detail = format!("buffer {buffer} of port {port} is not registered");
            return Err(refuse(name, detail));
        }
        Ok(buffer as i32)
    }
}

impl AgcDisplay for Display {
    fn buffers(&self) -> Result<Vec<(usize, u64)>, RegistryError> {
        let port = self.0.port()?;
        let buffers = port.slots.iter().enumerate();
        Ok(buffers
            .filter_map(|(index, slot)| slot.map(|(_, address)| (index, address)))
            .collect())
    }

    fn wait_safe(&self, port: u32, buffer: u32) -> Result<(), RegistryError> {
        let index = self.index(WAIT, port, buffer)?;
        let deadline = Instant::now() + LIMIT;
        let mut held = self.0.port()?;
        while held.pending.iter().any(|flip| flip.index == index) {
            let (sync, changed) = (&self.0.kernel.sync, &self.0.changed);
            let (port, late) = step(sync, changed, held, Some(deadline), WAIT)?;
            if late {
                let detail = format!("buffer {buffer} still has a flip queued after {LIMIT:?}");
                return Err(refuse(WAIT, detail));
            }
            held = port;
        }
        Ok(())
    }

    fn flip(&self, port: u32, buffer: u32, mode: u32, argument: i64) -> Result<(), RegistryError> {
        let index = self.index(FLIP, port, buffer)?;
        if mode != VSYNC {
            return Err(refuse(FLIP, format!("flip mode {mode}")));
        }
        let deadline = Instant::now() + LIMIT;
        loop {
            match crate::video_out_flip::submit(&self.0, index, argument, true)? {
                0 => return Ok(()),
                FLIP_QUEUE_FULL => {}
                code => return Err(refuse(FLIP, format!("buffer {buffer} answered {code:#x}"))),
            }
            let held = self.0.port()?;
            let (sync, changed) = (&self.0.kernel.sync, &self.0.changed);
            let (held, late) = step(sync, changed, held, Some(deadline), FLIP)?;
            // The next try takes the port's lock itself.
            drop(held);
            if late {
                let detail = format!("the flip queue stayed full for {LIMIT:?}");
                return Err(refuse(FLIP, detail));
            }
        }
    }
}
