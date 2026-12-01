//! Guest memory outside an import call (`os::GuestAccess`), for the GPU and the vblank thread.
//! Reads go straight to the guest process once the runner has answered `BASE` (the host address
//! of guest address 0); an image linked before that request existed answers `ERROR`, and reads
//! then use the pipe's `READ` like an import's arguments do. Writes use the pipe.

use std::sync::OnceLock;

use os::{GuestAccess, RegistryError};

use super::channel::Channel;
use super::context::decode;
use crate::services::platform::ProcessReader;

/// The requests are not made on behalf of a guest thread.
const NO_THREAD: u64 = 0;
/// Bytes per `WRITE` line: the runner reads lines of 16,384 characters.
const WRITE_CHUNK: usize = 4096;

pub(super) struct Access {
    channel: Channel,
    reader: Option<ProcessReader>,
    base: OnceLock<Option<u64>>,
}

impl Access {
    /// Access to `child`'s guest memory; a process that cannot be opened for reading leaves
    /// every read on the pipe.
    pub(super) fn open(channel: Channel, child: &std::process::Child) -> Self {
        Self {
            channel,
            reader: ProcessReader::open(child).ok(),
            base: OnceLock::new(),
        }
    }

    fn transact(&self, kind: &'static str, command: &str) -> Result<String, RegistryError> {
        self.channel
            .transact(NO_THREAD, command)
            .map_err(|error| RegistryError::new("lift protocol", kind, error))
    }

    /// The guest's host base address, asked once; `None` when the image cannot say.
    fn base(&self) -> Option<u64> {
        *self.base.get_or_init(|| {
            let line = self.transact("base", "BASE").ok()?;
            u64::from_str_radix(line.strip_prefix("BASE ")?, 16).ok()
        })
    }
}

impl GuestAccess for Access {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        if let (Some(reader), Some(base)) = (&self.reader, self.base()) {
            return reader
                .read(base.wrapping_add(address), bytes)
                .map_err(|error| {
                    let range = format!("{address:#x}+{:#x}", bytes.len());
                    RegistryError::new("guest memory", "read", format!("{range}: {error}"))
                });
        }
        let line = self.transact("read", &format!("READ {address:x} {:x}", bytes.len()))?;
        decode(&line, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        for (index, chunk) in bytes.chunks(WRITE_CHUNK).enumerate() {
            let at = address + (index * WRITE_CHUNK) as u64;
            let data: String = chunk.iter().map(|byte| format!("{byte:02x}")).collect();
            let line = self.transact("write", &format!("WRITE {at:x} {:x} {data}", chunk.len()))?;
            if line != "OK" {
                return Err(RegistryError::new("lift protocol", "write", line));
            }
        }
        Ok(())
    }
}
