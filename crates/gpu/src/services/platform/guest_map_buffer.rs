//! The guest map the device reads (`model::gfx10::guest_map`), kept in one host-visible
//! buffer between dispatches instead of copied in and out of each run. Its words are written
//! again only when the views or the imports changed; otherwise a run clears just the words the
//! module writes: the status word and the read and wanted bits. The CPU reads those back from
//! the same mapping after the run, which `Compute::run` waits for.

use std::sync::Arc;

use ash::vk;
use shader::guest_map::{STATUS, read_bits, words};

use super::context::Context;
use super::resources::HostBuffer;
use crate::model::Error;

const WORD: usize = 4;

#[derive(Default)]
pub(crate) struct KeptMap {
    buffer: Option<HostBuffer>,
    /// The bytes of the map in it.
    length: usize,
}

impl KeptMap {
    /// The buffer for a run of a map of `slots` slots: `fresh` words written into it, or, with
    /// none, its status word and bits cleared.
    pub fn prepare(
        &mut self,
        context: &Arc<Context>,
        slots: u32,
        fresh: Option<Vec<u8>>,
    ) -> Result<(vk::Buffer, u64), Error> {
        if let Some(fresh) = fresh {
            let small = |buffer: &HostBuffer| (buffer.size as usize) < fresh.len();
            if self.buffer.as_ref().is_none_or(small) {
                let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
                self.buffer = Some(HostBuffer::create(context, fresh.len() as u64, usage)?);
            }
            let buffer = self.buffer.as_mut().ok_or_else(missing)?;
            buffer.bytes_mut()[..fresh.len()].copy_from_slice(&fresh);
            self.length = fresh.len();
        }
        let length = self.length;
        if length != words(slots) as usize * WORD {
            return Err(Error::Driver(
                "the kept guest map isn't the map's size".into(),
            ));
        }
        let buffer = self.buffer.as_mut().ok_or_else(missing)?;
        let bytes = buffer.bytes_mut();
        let status = STATUS as usize * WORD;
        bytes[status..status + WORD].fill(0);
        bytes[read_bits(slots) as usize * WORD..length].fill(0);
        Ok((buffer.buffer, length as u64))
    }

    /// The map's words as the last run left them.
    pub fn bytes(&self) -> &[u8] {
        match &self.buffer {
            Some(buffer) => &buffer.bytes()[..self.length],
            None => &[],
        }
    }
}

fn missing() -> Error {
    Error::Driver("the guest map has no buffer".into())
}
