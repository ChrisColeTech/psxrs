//! The device's copies of kept vertex streams (BATCH.md, W-BATCH (c)). A draw given a kept
//! stream's bytes (`StreamBytes::Kept`) binds a copy of them in the device's own memory, made
//! and uploaded the first time those bytes are drawn, instead of putting them in draw memory,
//! which is the host's: the device then reads them without crossing the bus.
//!
//! A copy belongs to one `Arc` of kept bytes, which are never changed in place: new bytes for a
//! range are a new `Arc`, so a new copy, and **a copy is never written after its upload**. The
//! upload is waited for before `bind` returns, so before the batch that binds it is submitted.
//! A draw holds the copy until its batch has finished, so one let go meanwhile lives until then.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use crate::constants::{STREAM_BLOCK_BYTES, STREAM_CACHE_BYTES};
use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Blocks, Commands, HostBuffer, Piece};
use crate::services::stream_copies;

#[path = "stream_prune.rs"]
mod prune;

struct Entry {
    /// Held, so that no other allocation has its address while the entry exists.
    bytes: Arc<[u8]>,
    piece: Arc<Piece>,
    used: u64,
}

pub(super) struct StreamBuffers {
    /// By the address of the kept bytes.
    held: HashMap<usize, Entry>,
    blocks: Blocks,
    /// The room the copies held take with the host bytes they pin, and the most they may.
    bytes: u64,
    pub(super) limit: u64,
    /// The count of copies at which those nothing else holds are let go (`stream_prune.rs`).
    prune_at: usize,
    uses: u64,
    /// Kept between uploads while it is no larger than a block.
    staging: Option<HostBuffer>,
    commands: Commands,
    context: Arc<Context>,
    /// How many copies were uploaded.
    #[cfg(test)]
    pub uploads: usize,
}

impl StreamBuffers {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            held: HashMap::new(),
            blocks: Blocks::create(context),
            bytes: 0,
            limit: STREAM_CACHE_BYTES as u64,
            prune_at: prune::next_at(0),
            uses: 0,
            staging: None,
            commands: Commands::create(context)?,
            context: Arc::clone(context),
            #[cfg(test)]
            uploads: 0,
        })
    }

    /// The device's copy of `bytes`: the one made for this `Arc`, or one made and uploaded
    /// now, which the device has finished writing when this returns.
    pub fn bind(&mut self, bytes: &Arc<[u8]>) -> Result<Arc<Piece>, Error> {
        self.uses += 1;
        let key = Arc::as_ptr(bytes).cast::<u8>() as usize;
        if let Some(entry) = self.held.get_mut(&key)
            && Arc::ptr_eq(&entry.bytes, bytes)
        {
            entry.used = self.uses;
            return Ok(Arc::clone(&entry.piece));
        }
        let piece = Arc::new(self.upload(bytes)?);
        let entry = Entry {
            bytes: Arc::clone(bytes),
            piece: Arc::clone(&piece),
            used: self.uses,
        };
        self.bytes += prune::cost(&entry.bytes, entry.piece.room);
        if let Some(old) = self.held.insert(key, entry) {
            self.bytes -= prune::cost(&old.bytes, old.piece.room);
        }
        if self.bytes > self.limit {
            self.make_room();
        } else if self.held.len() >= self.prune_at {
            self.let_go_unheld();
        }
        Ok(piece)
    }

    /// Lets go of the copies whose bytes nothing else holds (no draw can bring those again),
    /// then of the least used, until three quarters of the limit are left; and frees the
    /// blocks that no copy holds. A draw that still holds a copy keeps it.
    fn make_room(&mut self) {
        let mut by_use: Vec<(bool, u64, usize, u64)> = self
            .held
            .iter()
            .map(|(key, entry)| {
                let wanted = Arc::strong_count(&entry.bytes) > 1;
                let cost = prune::cost(&entry.bytes, entry.piece.room);
                (wanted, entry.used, *key, cost)
            })
            .collect();
        by_use.sort_unstable();
        for (wanted, _, key, cost) in by_use {
            if wanted && self.bytes <= self.limit / 4 * 3 {
                break;
            }
            self.held.remove(&key);
            self.bytes -= cost;
        }
        self.blocks.trim();
        self.prune_at = prune::next_at(self.held.len());
    }

    /// A new piece holding `bytes`, uploaded and waited for.
    fn upload(&mut self, bytes: &[u8]) -> Result<Piece, Error> {
        let piece = self.blocks.take(bytes.len() as u64)?;
        if bytes.is_empty() {
            return Ok(piece);
        }
        let length = bytes.len() as u64;
        let mut staging = match self.staging.take() {
            Some(staging) if staging.size >= length => staging,
            _ => HostBuffer::create(&self.context, length, vk::BufferUsageFlags::TRANSFER_SRC)?,
        };
        staging.bytes_mut()[..bytes.len()].copy_from_slice(bytes);
        let (device, target) = (&self.context.device, piece.block.buffer);
        let region = vk::BufferCopy::default()
            .dst_offset(piece.offset)
            .size(length);
        let written = vk::BufferMemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::VERTEX_ATTRIBUTE_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(target)
            .offset(piece.offset)
            .size(length);
        let commands = &mut self.commands;
        let ran = stream_copies::uploaded(length, || {
            commands.run(None, None, |buffer| {
                let (from, to) = (
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::VERTEX_INPUT,
                );
                // SAFETY: the buffer is recording; the staging buffer holds `length` bytes and the
                // piece has room for them; both outlive the submission, which `run` waits for. The
                // barrier orders the copy before every vertex read submitted after it.
                unsafe {
                    device.cmd_copy_buffer(buffer, staging.buffer, target, &[region]);
                    let none = vk::DependencyFlags::empty();
                    device.cmd_pipeline_barrier(buffer, from, to, none, &[], &[written], &[]);
                }
                Ok(())
            })
        });
        if staging.size <= STREAM_BLOCK_BYTES {
            self.staging = Some(staging);
        }
        ran?;
        #[cfg(test)]
        {
            self.uploads += 1;
        }
        Ok(piece)
    }

    /// The copy held for `bytes`, if any. Changes nothing.
    #[cfg(test)]
    pub fn held(&self, bytes: &Arc<[u8]>) -> Option<Arc<Piece>> {
        let key = Arc::as_ptr(bytes).cast::<u8>() as usize;
        let entry = self.held.get(&key)?;
        Arc::ptr_eq(&entry.bytes, bytes).then(|| Arc::clone(&entry.piece))
    }

    /// The blocks of device memory it holds.
    #[cfg(test)]
    pub fn blocks(&self) -> &Blocks {
        &self.blocks
    }
}

#[cfg(test)]
#[path = "tests/stream_buffers.rs"]
mod tests;
