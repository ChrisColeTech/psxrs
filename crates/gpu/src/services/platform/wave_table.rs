//! The wave model's page table (`wave_memory.rs`, `shader::wave_layout`): a directory word per
//! GiB, then two words per 16 KiB page of each GiB that has a piece of guest memory. The table
//! is made once and updated page by page as pieces come and go, so a displaced generation costs
//! the pages that moved, not every page of the guest (docs/waves/M7.md §21).

use std::collections::BTreeMap;
use std::sync::Arc;

use ash::vk;
use shader::wave_layout::{DIRECTORY_ENTRIES, GIB_SHIFT, PAGE_SHIFT, PAGES_PER_GIB};

use super::context::Context;
use super::resources::HostBuffer;
use crate::model::Error;

/// The guest's 40-bit space has this many GiB directories; a piece past them is an error.
const SPAN: u64 = 1 << 40;

pub(super) struct Table {
    context: Arc<Context>,
    buffer: HostBuffer,
    /// GiB to its block's first slot.
    blocks: BTreeMap<u64, usize>,
    slots: usize,
}

impl Table {
    pub fn create(context: Arc<Context>) -> Result<Self, Error> {
        let buffer = Self::make(&context, DIRECTORY_ENTRIES as usize)?;
        Ok(Self {
            context,
            buffer,
            blocks: BTreeMap::new(),
            slots: 0,
        })
    }

    fn make(context: &Arc<Context>, words: usize) -> Result<HostBuffer, Error> {
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let mut buffer = HostBuffer::create(context, (words * 4) as u64, usage)?;
        buffer.bytes_mut().fill(0);
        Ok(buffer)
    }

    /// The buffer the module binds, and its bytes.
    pub fn handle(&self) -> (vk::Buffer, u64) {
        (self.buffer.buffer, self.buffer.size)
    }

    /// The words the table holds now.
    fn words(&self) -> usize {
        (self.buffer.size / 4) as usize
    }

    fn put_u32(&mut self, word: usize, value: u32) {
        let at = word * 4;
        self.buffer.bytes_mut()[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u64(&mut self, word: usize, value: u64) {
        let at = word * 4;
        self.buffer.bytes_mut()[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    /// The GiB's block, made (and the table grown) when it has none.
    fn block(&mut self, gib: u64) -> Result<usize, Error> {
        if gib >= u64::from(DIRECTORY_ENTRIES) || (gib << GIB_SHIFT) >= SPAN {
            return Err(Error::Driver(format!(
                "a wave-model piece in GiB {gib}, past the guest's {SPAN:#x} bytes"
            )));
        }
        if let Some(first) = self.blocks.get(&gib) {
            return Ok(*first);
        }
        let first = self.slots;
        let needed = DIRECTORY_ENTRIES as usize + 2 * (first + PAGES_PER_GIB as usize);
        if needed > self.words() {
            let mut grown = Self::make(&self.context, needed)?;
            let held = self.buffer.size as usize;
            grown.bytes_mut()[..held].copy_from_slice(&self.buffer.bytes()[..held]);
            self.buffer = grown;
        }
        self.slots += PAGES_PER_GIB as usize;
        self.put_u32(gib as usize, first as u32 + 1);
        self.blocks.insert(gib, first);
        Ok(first)
    }

    /// One 16 KiB page's pair of words.
    fn slot(&mut self, page: u64) -> Result<usize, Error> {
        let gib = page >> GIB_SHIFT;
        let first = self.block(gib)?;
        let within = (page >> PAGE_SHIFT) & (u64::from(PAGES_PER_GIB) - 1);
        Ok(DIRECTORY_ENTRIES as usize + 2 * (first + within as usize))
    }

    /// `[at, at + bytes)` now holds `device`: every page's first byte names its device address.
    pub fn map(&mut self, at: u64, bytes: u64, device: u64) -> Result<(), Error> {
        let end = at.checked_add(bytes).ok_or_else(|| overflow(at, bytes))?;
        let mut page = at;
        while page < end {
            let slot = self.slot(page)?;
            self.put_u64(slot, device + (page - at));
            page += 1 << PAGE_SHIFT;
        }
        Ok(())
    }

    /// `[at, at + bytes)` has no piece: its pages name no address.
    pub fn unmap(&mut self, at: u64, bytes: u64) -> Result<(), Error> {
        let end = at.checked_add(bytes).ok_or_else(|| overflow(at, bytes))?;
        let mut page = at;
        while page < end {
            let slot = self.slot(page)?;
            self.put_u64(slot, 0);
            page += 1 << PAGE_SHIFT;
        }
        Ok(())
    }
}

fn overflow(at: u64, bytes: u64) -> Error {
    Error::Driver(format!(
        "a wave-model piece at {at:#x}+{bytes:#x} overflows"
    ))
}
