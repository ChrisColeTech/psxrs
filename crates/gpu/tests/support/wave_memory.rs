//! Guest memory for the wave model's device tests (`wave_model.rs`, `wave_image_store.rs`):
//! a page-aligned run of a large allocation in this process (the system's own pages, which
//! the device imports as the runner's window is imported), written as a dispatch's stored
//! images are written back. Opt-in: `PSXRS_VULKAN=1`.

use std::sync::atomic::{AtomicU32, Ordering};

use os::sections::{GuestSection, GuestSections};
use os::{GuestAccess, RegistryError};

/// Where the buffer is in the guest, the texture after it, and the bytes the test holds.
pub const GUEST: u64 = 0x1000_0000;
pub const TEXTURE: u64 = GUEST + 0x1_0000;
const BYTES: u64 = 2 << 20;
const PAGE: usize = 0x4000;
pub const POISON: u32 = 0xcccc_cccc;

pub struct Memory {
    words: Vec<AtomicU32>,
    first: usize,
}

impl Memory {
    pub fn new() -> Self {
        let words: Vec<_> = (0..(BYTES as usize + PAGE) / 4)
            .map(|_| AtomicU32::new(POISON))
            .collect();
        let start = words.as_ptr() as usize;
        let first = (start.next_multiple_of(PAGE) - start) / 4;
        Self { words, first }
    }

    /// `count` words from `GUEST`.
    pub fn read(&self, count: usize) -> Vec<u32> {
        self.read_at(GUEST, count)
    }

    pub fn read_at(&self, address: u64, count: usize) -> Vec<u32> {
        let first = self.first + (address - GUEST) as usize / 4;
        let words = &self.words[first..first + count];
        words.iter().map(|it| it.load(Ordering::Relaxed)).collect()
    }

    pub fn put(&mut self, address: u64, word: u32) {
        let index = self.first + (address - GUEST) as usize / 4;
        self.words[index].store(word, Ordering::Relaxed);
    }

    /// The word holding guest byte `place` (counted from `GUEST`).
    fn word(&self, address: u64, place: usize) -> Result<&AtomicU32, RegistryError> {
        let outside = || RegistryError::new("test", "access", format!("{address:#x}"));
        let at = address.checked_sub(GUEST).ok_or_else(outside)? as usize;
        self.words[self.first..]
            .get((at + place) / 4)
            .ok_or_else(outside)
    }
}

impl GuestSections for Memory {
    fn generation(&self) -> u64 {
        0
    }

    fn live(&self) -> Vec<GuestSection> {
        vec![GuestSection {
            address: GUEST,
            size: BYTES,
            offset: 0,
            serial: 0,
        }]
    }

    fn open(&self, _section: &GuestSection) -> Result<u64, String> {
        Ok(self.words[self.first..].as_ptr() as u64)
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let shift = (address % 4) as usize;
        for (index, byte) in bytes.iter_mut().enumerate() {
            let word = self.word(address - shift as u64, index + shift)?;
            *byte = word.load(Ordering::Relaxed).to_le_bytes()[(index + shift) % 4];
        }
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let shift = (address % 4) as usize;
        for (index, byte) in bytes.iter().enumerate() {
            let word = self.word(address - shift as u64, index + shift)?;
            let mut held = word.load(Ordering::Relaxed).to_le_bytes();
            held[(index + shift) % 4] = *byte;
            word.store(u32::from_le_bytes(held), Ordering::Relaxed);
        }
        Ok(())
    }

    fn sections(&self) -> Option<&dyn GuestSections> {
        Some(self)
    }
}

pub fn enabled() -> bool {
    let on = std::env::var("PSXRS_VULKAN").as_deref() == Ok("1");
    if !on {
        println!("skipped: set PSXRS_VULKAN=1");
    }
    on
}
