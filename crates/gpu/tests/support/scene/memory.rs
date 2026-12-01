//! The synthetic guest's memory: one run of bytes from `BASE`.

use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

pub const BASE: u64 = 0x10_0000;

pub struct Memory(Mutex<Vec<u8>>);

impl Memory {
    pub fn new(bytes: usize) -> Self {
        Self(Mutex::new(vec![0; bytes]))
    }

    pub fn put(&self, address: u64, bytes: &[u8]) {
        let start = (address - BASE) as usize;
        self.0.lock().expect("memory")[start..start + bytes.len()].copy_from_slice(bytes);
    }

    pub fn words(&self, address: u64, words: &[u32]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.put(address, &bytes);
    }

    pub fn floats(&self, address: u64, floats: &[f32]) {
        let words: Vec<u32> = floats.iter().map(|float| float.to_bits()).collect();
        self.words(address, &words);
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        if bytes.is_empty() {
            return Ok(());
        }
        let memory = self.0.lock().expect("memory");
        let start = address.wrapping_sub(BASE) as usize;
        let source = memory
            .get(start..start + bytes.len())
            .ok_or_else(|| RegistryError::new("test memory", "read", format!("{address:#x}")))?;
        bytes.copy_from_slice(source);
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.0.lock().expect("memory");
        let start = address.wrapping_sub(BASE) as usize;
        memory
            .get_mut(start..start.saturating_add(bytes.len()))
            .ok_or_else(|| RegistryError::new("test memory", "write", format!("{address:#x}")))?
            .copy_from_slice(bytes);
        Ok(())
    }
}
