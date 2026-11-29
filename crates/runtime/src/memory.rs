use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryError {
    pub address: u64,
    pub size: usize,
}

impl Display for MemoryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "guest memory access at {:#x} has size {}",
            self.address, self.size
        )
    }
}

impl std::error::Error for MemoryError {}

/// Checked memory used by probes and Rust-side differential tests.
pub struct ProbeMemory {
    base: u64,
    bytes: Vec<u8>,
}

impl ProbeMemory {
    pub fn new(base: u64, size: usize) -> Self {
        Self {
            base,
            bytes: vec![0; size],
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn read(&self, address: u64, size: usize) -> Result<u64, MemoryError> {
        let range = self.range(address, size)?;
        Ok(self.bytes[range]
            .iter()
            .enumerate()
            .fold(0, |value, (shift, byte)| {
                value | (u64::from(*byte) << (shift * 8))
            }))
    }

    pub fn write(&mut self, address: u64, size: usize, value: u64) -> Result<(), MemoryError> {
        let range = self.range(address, size)?;
        for (shift, byte) in self.bytes[range].iter_mut().enumerate() {
            *byte = (value >> (shift * 8)) as u8;
        }
        Ok(())
    }

    fn range(&self, address: u64, size: usize) -> Result<std::ops::Range<usize>, MemoryError> {
        let offset = address
            .checked_sub(self.base)
            .and_then(|value| usize::try_from(value).ok());
        let end = offset.and_then(|value| value.checked_add(size));
        match (offset, end) {
            (Some(start), Some(end)) if end <= self.bytes.len() => Ok(start..end),
            _ => Err(MemoryError { address, size }),
        }
    }
}
