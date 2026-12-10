//! The guest bytes a packet's own write covers (`operation.rs`), so the renderer lets go of
//! only the texture reads they overlap (`Renderer::guest_wrote`). `None` is a write this does
//! not place, and then every read goes.

use super::memory::words;
use crate::constants::opcodes::{
    DMA_DATA, EVENT_WRITE, OCCLUSION_PAIRS, PIXEL_PIPE_STAT_DUMP, RELEASE_MEMORY, WRITE_DATA,
};

/// `DMA_DATA`'s memory destinations (`transfers.rs`), and its register-destination bit.
const DMA_MEMORY: [u32; 2] = [0, 3];
const DMA_TARGET_IS_REGISTER: u32 = 1 << 27;

/// The address and byte count `opcode`'s packet wrote, from its body.
pub(super) fn written(opcode: u8, body: &[u32]) -> Option<(u64, u64)> {
    let address = |low: u32, high: u32| u64::from(low) | u64::from(high) << 32;
    match opcode {
        WRITE_DATA => {
            let [_, low, high] = words(body).ok()?;
            let data = body.len().checked_sub(3)? as u64;
            Some((address(low, high), data * 4))
        }
        DMA_DATA => {
            let [control, _, _, low, high, command] = words(body).ok()?;
            let memory = DMA_MEMORY.contains(&(control >> 20 & 3));
            let into_memory = memory && command & DMA_TARGET_IS_REGISTER == 0;
            // A transfer into the GDS or registers writes no guest memory.
            let count = u64::from(command & 0x1f_ffff) * u64::from(into_memory);
            Some((address(low, high), count))
        }
        RELEASE_MEMORY => {
            let [_, control, low, high, data_low] = words(body).ok()?;
            let count = match control >> 29 & 7 {
                0 => 0,
                1 => 4,
                2..=4 => 8,
                // GDS words: the count is in the data word's high half.
                5 => u64::from(data_low >> 16 & 0xffff) * 4,
                _ => return None,
            };
            Some((address(low, high), count))
        }
        // An occlusion dump: the first count of each pair (`memory::event`).
        EVENT_WRITE => {
            let [control, low, high] = words(body).ok()?;
            let dump = control >> 8 & 0xf == 1 && control & 0x3f == PIXEL_PIPE_STAT_DUMP;
            dump.then(|| (address(low, high), (OCCLUSION_PAIRS - 1) * 16 + 8))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "tests/written.rs"]
mod tests;
