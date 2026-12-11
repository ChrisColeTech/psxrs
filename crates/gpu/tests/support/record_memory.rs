//! Guest memory made of a real record's blobs (`gpu::formats::compute_record`, docs/waves/
//! W2c.md §3): each blob a section at its own guest address, in page-aligned memory of this
//! process (the system's own pages, imported as the runner's are). An address no blob holds
//! can't be read or written. Opt-in device runs: `PSXRS_VULKAN=1`.

use std::sync::atomic::{AtomicU32, Ordering};

use gpu::formats::compute_record::ComputeRecord;
use os::sections::{GuestSection, GuestSections};
use os::{GuestAccess, RegistryError};

const PAGE: usize = 0x4000;

struct Section {
    address: u64,
    bytes: u64,
    words: Vec<AtomicU32>,
    first: usize,
}

impl Section {
    fn new(address: u64, bytes: &[u8]) -> Self {
        let count = bytes.len().div_ceil(4);
        let words: Vec<_> = (0..count + PAGE / 4).map(|_| AtomicU32::new(0)).collect();
        let start = words.as_ptr() as usize;
        let first = (start.next_multiple_of(PAGE) - start) / 4;
        for (i, chunk) in bytes.chunks(4).enumerate() {
            let mut word = [0; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            words[first + i].store(u32::from_le_bytes(word), Ordering::Relaxed);
        }
        Self {
            address,
            bytes: bytes.len() as u64,
            words,
            first,
        }
    }

    fn word(&self, offset: u64) -> &AtomicU32 {
        &self.words[self.first + offset as usize / 4]
    }
}

pub struct RecordMemory {
    sections: Vec<Section>,
}

impl RecordMemory {
    pub fn new(record: &ComputeRecord) -> Self {
        let sections = (record.blobs.iter())
            .map(|(at, bytes)| Section::new(*at, bytes))
            .collect();
        Self { sections }
    }

    /// Each blob's bytes as they are now, in the record's order.
    pub fn blobs(&self) -> Vec<(u64, Vec<u8>)> {
        let read = |section: &Section| {
            let mut bytes = vec![0; section.bytes as usize];
            for (i, chunk) in bytes.chunks_mut(4).enumerate() {
                let word = section.word(4 * i as u64).load(Ordering::Relaxed);
                chunk.copy_from_slice(&word.to_le_bytes()[..chunk.len()]);
            }
            (section.address, bytes)
        };
        self.sections.iter().map(read).collect()
    }

    /// The section holding `[address, address + count)`, and the offset there.
    fn find(&self, address: u64, count: usize) -> Result<(&Section, u64), RegistryError> {
        let inside = |it: &&Section| {
            address >= it.address && address + count as u64 <= it.address + it.bytes
        };
        let found = self.sections.iter().find(inside);
        let outside = || {
            let holds = |it: &&Section| address >= it.address && address < it.address + it.bytes;
            let blob = self
                .sections
                .iter()
                .find(holds)
                .map(|it| (it.address, it.bytes));
            let text = format!("{address:#x}, {count:#x} bytes (the blob there: {blob:x?})");
            RegistryError::new("record", "access", text)
        };
        found
            .map(|it| (it, address - it.address))
            .ok_or_else(outside)
    }
}

impl GuestSections for RecordMemory {
    fn generation(&self) -> u64 {
        0
    }

    fn live(&self) -> Vec<GuestSection> {
        let section = |(serial, it): (u64, &Section)| GuestSection {
            address: it.address,
            size: it.bytes,
            offset: 0,
            serial,
        };
        (0..).zip(&self.sections).map(section).collect()
    }

    fn open(&self, section: &GuestSection) -> Result<u64, String> {
        let found = self
            .sections
            .iter()
            .find(|it| it.address == section.address);
        let found = found.ok_or_else(|| format!("no section at {:#x}", section.address))?;
        Ok(found.words[found.first..].as_ptr() as u64)
    }
}

impl GuestAccess for RecordMemory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let (section, offset) = self.find(address, bytes.len())?;
        for (index, byte) in bytes.iter_mut().enumerate() {
            let at = offset + index as u64;
            let word = section.word(at & !3).load(Ordering::Relaxed);
            *byte = word.to_le_bytes()[(at % 4) as usize];
        }
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let (section, offset) = self.find(address, bytes.len())?;
        for (index, byte) in bytes.iter().enumerate() {
            let at = offset + index as u64;
            let word = section.word(at & !3);
            let mut held = word.load(Ordering::Relaxed).to_le_bytes();
            held[(at % 4) as usize] = *byte;
            word.store(u32::from_le_bytes(held), Ordering::Relaxed);
        }
        Ok(())
    }

    fn sections(&self) -> Option<&dyn GuestSections> {
        Some(self)
    }
}
