//! Texture uploads not waited for (docs/waves/FLWIN-STALL.md item 3). A submission waits on
//! the device for the stream's last one (`queue.rs`), so an upload waited for was a wait for
//! every dispatch and draw sent before it: at First Light's cutscene shots (a burst of about
//! 850 ms of compute), each new texture held the recorder that long. An upload is sent and its
//! staging bytes and images are kept until the device is done with it; the draws that sample
//! the images come after it in the queue, whose order and the upload's own barrier make them
//! see the texels. A slot is waited for only when all are in flight. On other hosts each
//! upload is still waited for at once, as it was.

use std::sync::Arc;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, HostBuffer, Image};

/// The uploads that may be in flight at once.
const SLOTS: usize = 8;

/// One slot: its commands (dropped first, which waits for them) and what it keeps alive.
struct Slot {
    commands: Commands,
    kept: Option<(HostBuffer, Vec<Arc<Image>>)>,
}

pub(super) struct Uploads {
    slots: Vec<Slot>,
    next: usize,
}

impl Uploads {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        let mut slots = Vec::with_capacity(SLOTS);
        for _ in 0..SLOTS {
            let commands = Commands::create(context)?;
            slots.push(Slot {
                commands,
                kept: None,
            });
        }
        Ok(Self { slots, next: 0 })
    }

    /// Lets go of what each upload the device is done with kept: its images then live only as
    /// long as the textures' cache and the draws hold them.
    pub fn release_done(&mut self) -> Result<(), Error> {
        for slot in &mut self.slots {
            if slot.kept.is_some() && slot.commands.sent_done() {
                slot.commands.wait_sent()?;
                slot.kept = None;
            }
        }
        Ok(())
    }

    /// A command buffer to record one upload into: the next slot's, once its last upload
    /// is done.
    pub fn begin(&mut self) -> Result<vk::CommandBuffer, Error> {
        let slot = &mut self.slots[self.next];
        slot.commands.wait_sent()?;
        slot.kept = None;
        slot.commands.begin()
    }

    /// Sends the upload recorded since `begin`, keeping `staging` and `images` until the
    /// device is done with it.
    pub fn send(&mut self, staging: HostBuffer, images: Vec<Arc<Image>>) -> Result<(), Error> {
        let index = self.next;
        self.next = (index + 1) % self.slots.len();
        let slot = &mut self.slots[index];
        slot.commands.send(None, None)?;
        slot.kept = Some((staging, images));
        if !cfg!(windows) {
            slot.commands.wait_sent()?;
            slot.kept = None;
        }
        Ok(())
    }
}
