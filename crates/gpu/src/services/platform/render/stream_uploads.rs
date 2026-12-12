//! The uploads of the device's copies of kept streams (`stream_buffers.rs`), recorded as the
//! copies are made and sent once, without a wait, ahead of the batch whose draws bind them:
//! every submission waits on the device for the one before it (`queue.rs`), so the batch reads
//! what the uploads wrote. A wait for each upload waited for every batch in flight.
//!
//! A set is one command buffer with the staging bytes its copies read and the blocks they
//! write, all held until the device has finished with it; then it is used again.

use std::collections::VecDeque;
use std::sync::Arc;

use ash::vk;

use crate::constants::{STREAM_STAGING_BYTES, STREAM_UPLOAD_SETS};
use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Block, Commands, HostBuffer, Piece};

struct Set {
    /// First, so that it is dropped, and so waited for, before what its copies touch.
    commands: Commands,
    staging: Vec<HostBuffer>,
    /// The bytes of the last staging buffer its copies read.
    used: u64,
    blocks: Vec<Arc<Block>>,
}

impl Set {
    /// The staging buffer holding `bytes`, and where in it.
    fn stage(&mut self, context: &Arc<Context>, bytes: &[u8]) -> Result<(vk::Buffer, u64), Error> {
        let length = bytes.len() as u64;
        let fits = |it: &HostBuffer| it.size.saturating_sub(self.used) >= length;
        if !self.staging.last().is_some_and(fits) {
            let size = length.max(STREAM_STAGING_BYTES);
            let usage = vk::BufferUsageFlags::TRANSFER_SRC;
            self.staging.push(HostBuffer::create(context, size, usage)?);
            self.used = 0;
        }
        let at = self.used;
        let Some(staging) = self.staging.last_mut() else {
            return Err(Error::Driver("no staging buffer for a stream".into()));
        };
        staging.bytes_mut()[at as usize..][..bytes.len()].copy_from_slice(bytes);
        self.used += length.next_multiple_of(4);
        Ok((staging.buffer, at))
    }

    /// Ready for new copies: the device has finished with the old ones.
    fn restart(&mut self) {
        self.staging.truncate(1);
        self.staging.retain(|it| it.size <= STREAM_STAGING_BYTES);
        self.used = 0;
        self.blocks.clear();
    }
}

pub(super) struct Uploads {
    context: Arc<Context>,
    /// The set being recorded, not yet sent.
    open: Option<Set>,
    /// Sent and not known to be finished, oldest first.
    sent: VecDeque<Set>,
    spare: Vec<Set>,
}

impl Uploads {
    pub fn create(context: &Arc<Context>) -> Self {
        Self {
            context: Arc::clone(context),
            open: None,
            sent: VecDeque::new(),
            spare: Vec::new(),
        }
    }

    /// Whether copies are recorded that `send` has not sent.
    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Records a copy of `bytes` into `piece`. The device holds them after the next `send`.
    pub fn copy(&mut self, bytes: &[u8], piece: &Piece) -> Result<(), Error> {
        let mut set = match self.open.take() {
            Some(set) => set,
            None => self.begun()?,
        };
        let copied = record(&self.context, &mut set, bytes, piece);
        self.open = Some(set);
        copied
    }

    /// Sends the copies recorded since the last send, waiting for nothing.
    pub fn send(&mut self) -> Result<(), Error> {
        let Some(mut set) = self.open.take() else {
            return Ok(());
        };
        let sent = set.commands.send(None, None).map(drop);
        self.sent.push_back(set);
        sent
    }

    /// A set whose commands are recording: a spare one, a new one, or, when as many as may
    /// be are in flight, the oldest of those once the device has finished with it.
    fn begun(&mut self) -> Result<Set, Error> {
        while self.sent.front().is_some_and(|it| it.commands.sent_done()) {
            self.retire()?;
        }
        if self.spare.is_empty() && self.sent.len() >= STREAM_UPLOAD_SETS {
            self.retire()?;
        }
        let mut set = match self.spare.pop() {
            Some(set) => set,
            None => Set {
                commands: Commands::create(&self.context)?,
                staging: Vec::new(),
                used: 0,
                blocks: Vec::new(),
            },
        };
        set.commands.begin()?;
        Ok(set)
    }

    /// Waits for the oldest set in flight and makes it a spare one. On an error the set is
    /// dropped with its commands, which keep what the device may still use (`commands.rs`).
    fn retire(&mut self) -> Result<(), Error> {
        let Some(mut set) = self.sent.pop_front() else {
            return Ok(());
        };
        set.commands.wait_sent()?;
        set.restart();
        self.spare.push(set);
        Ok(())
    }
}

fn record(context: &Arc<Context>, set: &mut Set, bytes: &[u8], piece: &Piece) -> Result<(), Error> {
    let length = bytes.len() as u64;
    let (staging, at) = set.stage(context, bytes)?;
    set.blocks.push(Arc::clone(&piece.block));
    let (buffer, target) = (set.commands.buffer, piece.block.buffer);
    let region = vk::BufferCopy::default()
        .src_offset(at)
        .dst_offset(piece.offset)
        .size(length);
    let written = vk::BufferMemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
        // Kept storage buffers are read by the shaders too (`sets.rs`, R5b).
        .dst_access_mask(vk::AccessFlags::VERTEX_ATTRIBUTE_READ | vk::AccessFlags::SHADER_READ)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(target)
        .offset(piece.offset)
        .size(length);
    let (from, to) = (
        vk::PipelineStageFlags::TRANSFER,
        vk::PipelineStageFlags::ALL_GRAPHICS,
    );
    let device = &context.device;
    // SAFETY: the set's buffer is recording; the staging buffer holds `length` bytes at `at`
    // and the piece has room for them; the set holds the staging buffer and the piece's block
    // until its submission has been waited for. The barrier orders the copy before every
    // draw's read submitted after it, a stream's or a storage binding's.
    unsafe {
        device.cmd_copy_buffer(buffer, staging, target, &[region]);
        let none = vk::DependencyFlags::empty();
        device.cmd_pipeline_barrier(buffer, from, to, none, &[], &[written], &[]);
    }
    Ok(())
}
