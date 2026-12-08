//! Guest memory for the wave model's dispatches (`shader::compile_wave`): every committed run
//! of the guest's memory (`os::sections`) imported (`VK_EXT_external_memory_host`) in pieces on
//! a fixed grid, so a run that grows keeps most of its pieces, and the page table the module
//! reads them through (`shader::wave_layout`): a word per GiB naming its block of slots, then
//! each 16 KiB page's device address. A run that is gone has its pieces freed at the next
//! sync; every dispatch has been waited for by then.

use std::collections::BTreeMap;
use std::sync::Arc;

use ash::vk;
use os::sections::GuestSections;
use shader::wave_layout::{DIRECTORY_ENTRIES, GIB_SHIFT, PAGE_SHIFT, PAGES_PER_GIB};

use super::context::Context;
use super::guest_import_calls::{Piece, import};
use super::resources::HostBuffer;
use crate::model::Error;

/// The grid pieces are cut on, and the most one piece imports.
const PIECE: u64 = 256 << 20;

pub(super) struct WaveMemory {
    context: Arc<Context>,
    host: ash::ext::external_memory_host::Device,
    generation: Option<u64>,
    /// By guest address: bytes, and the import.
    pieces: BTreeMap<u64, (u64, Piece)>,
    table: Option<HostBuffer>,
}

impl WaveMemory {
    /// Refused by name on a device without `guest_addresses`.
    pub fn create(context: Arc<Context>) -> Result<Self, Error> {
        if !context.supported.guest_addresses {
            let reason = "the wave model reads guest memory by address, and the device can't \
                          (VK_EXT_external_memory_host and bufferDeviceAddress)";
            return Err(Error::Unsupported(reason.into()));
        }
        let host = ash::ext::external_memory_host::Device::new(&context.instance, &context.device);
        Ok(Self {
            context,
            host,
            generation: None,
            pieces: BTreeMap::new(),
            table: None,
        })
    }

    /// The pieces the live runs cut into: guest address, bytes, this process's pointer.
    fn wanted(sections: &dyn GuestSections) -> Result<Vec<(u64, u64, u64)>, Error> {
        let mut wanted = Vec::new();
        for section in sections.live() {
            let host = sections.open(&section).map_err(Error::Driver)?;
            let end = section.address + section.size;
            let mut at = section.address;
            while at < end {
                let next = ((at / PIECE + 1) * PIECE).min(end);
                wanted.push((at, next - at, host + (at - section.address)));
                at = next;
            }
        }
        Ok(wanted)
    }

    /// Follows the guest's committed memory; answers the page table's buffer and bytes.
    pub fn sync(&mut self, sections: &dyn GuestSections) -> Result<(vk::Buffer, u64), Error> {
        let generation = sections.generation();
        if self.generation != Some(generation) || self.table.is_none() {
            let wanted = Self::wanted(sections)?;
            let kept: Vec<(u64, u64)> = wanted.iter().map(|it| (it.0, it.1)).collect();
            let gone: Vec<u64> = (self.pieces.iter())
                .filter(|(at, (bytes, _))| !kept.contains(&(**at, *bytes)))
                .map(|(at, _)| *at)
                .collect();
            for at in gone {
                if let Some((_, piece)) = self.pieces.remove(&at) {
                    piece.free(&self.context);
                }
            }
            for (at, bytes, pointer) in wanted {
                if self.pieces.contains_key(&at) {
                    continue;
                }
                let piece = import(&self.context, &self.host, pointer as usize, bytes)
                    .map_err(|error| imported(at, bytes, error))?;
                self.pieces.insert(at, (bytes, piece));
            }
            self.table = Some(self.table_buffer()?);
            self.generation = Some(generation);
        }
        let table = self.table.as_ref();
        let table = table.ok_or_else(|| Error::Driver("the page table was not made".into()))?;
        Ok((table.buffer, table.size))
    }

    fn table_buffer(&self) -> Result<HostBuffer, Error> {
        let directory = DIRECTORY_ENTRIES as usize;
        let mut words = vec![0u32; directory];
        let mut blocks: BTreeMap<u64, usize> = BTreeMap::new();
        for (&start, (bytes, piece)) in &self.pieces {
            for page in (start..start + bytes).step_by(1 << PAGE_SHIFT) {
                let gib = page >> GIB_SHIFT;
                if gib >= u64::from(DIRECTORY_ENTRIES) {
                    continue;
                }
                let block = *blocks.entry(gib).or_insert_with(|| {
                    let first = (words.len() - directory) / 2;
                    words.resize(words.len() + 2 * PAGES_PER_GIB as usize, 0);
                    words[gib as usize] = first as u32 + 1;
                    first
                });
                let slot = block + ((page >> PAGE_SHIFT) & u64::from(PAGES_PER_GIB - 1)) as usize;
                let device = piece.address + (page - start);
                words[directory + 2 * slot] = device as u32;
                words[directory + 2 * slot + 1] = (device >> 32) as u32;
            }
        }
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let mut table = HostBuffer::create(&self.context, bytes.len() as u64, usage)?;
        table.bytes_mut()[..bytes.len()].copy_from_slice(&bytes);
        Ok(table)
    }
}

fn imported(at: u64, bytes: u64, error: Error) -> Error {
    Error::Driver(format!(
        "the wave model's import of guest memory {at:#x}+{bytes:#x}: {error}"
    ))
}

impl Drop for WaveMemory {
    fn drop(&mut self) {
        // Every dispatch was waited for, so nothing on the device uses them.
        let pieces = std::mem::take(&mut self.pieces);
        pieces
            .values()
            .for_each(|(_, piece)| piece.free(&self.context));
    }
}
