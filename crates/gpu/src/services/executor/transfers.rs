//! `IT_DMA_DATA`: the command processor copies bytes from memory to memory or into registers,
//! or fills memory with the packet's own word.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pm4_cmds.h:523-572` (the control word:
//! destination select in bits 20-21, source select in bits 29-30; 0 and 3 are memory, 1 is the
//! GDS, source 2 is the packet's word; then the source address or word, the destination
//! address, and the byte count in the low 21 bits of the last word), `liverpool.cpp:652-687`.
//! The last word's upper bits are the AMD driver's (`sid.h`, `PKT3_CP_DMA_CMD_*`): bit 26 the
//! source is a register, bit 27 the destination is a register (a byte offset in register
//! space), bit 28 and 29 the source and destination do not advance. A word source fills the
//! whole count with the word repeated (Mesa `si_cp_dma.c`, which clears buffers with this
//! packet); the first reference writes the word once.
//! Seen in a title (Neptunia x SK): memory read through the cache into register byte offset
//! 0x3022c without advancing, before each draw. It is Gnmx warming the cache with the bytes
//! of a shader; the register keeps the last word and nothing reads it. The first reference
//! skips a transfer to that offset.

use os::GuestAccess;

use super::memory::{store, words};
use crate::model::Registers;

const MEMORY: u32 = 0;
const MEMORY_THROUGH_CACHE: u32 = 3;
const GDS: u32 = 1;
const PACKET_WORD: u32 = 2;
const SOURCE_IS_REGISTER: u32 = 1 << 26;
const TARGET_IS_REGISTER: u32 = 1 << 27;
const TARGET_STAYS: u32 = 1 << 29;

pub(super) fn dma_data(
    body: &[u32],
    registers: &mut Registers,
    gds: &mut [u8],
    memory: &dyn GuestAccess,
) -> Result<(), String> {
    let [
        control,
        source_low,
        source_high,
        target_low,
        target_high,
        command,
    ] = words(body)?;
    let (source, target) = (control >> 29 & 3, control >> 20 & 3);
    let count = (command & 0x1f_ffff) as usize;
    if command & SOURCE_IS_REGISTER != 0 {
        return Err(format!(
            "a DMA transfer out of register space at {source_low:#x}"
        ));
    }
    let bytes: Vec<u8> = match source {
        MEMORY | MEMORY_THROUGH_CACHE => {
            let address = u64::from(source_low) | u64::from(source_high) << 32;
            let mut bytes = vec![0u8; count];
            let read = memory.read(address, &mut bytes);
            read.map_err(|error| error.to_string())?;
            bytes
        }
        PACKET_WORD => {
            let word = source_low.to_le_bytes();
            word.iter().copied().cycle().take(count).collect()
        }
        GDS => {
            let range = gds_range(source_low, count, gds)?;
            gds[range].to_vec()
        }
        other => return Err(format!("a DMA transfer from source {other}")),
    };
    if command & TARGET_IS_REGISTER == 0 {
        return match target {
            MEMORY | MEMORY_THROUGH_CACHE => {
                let address = u64::from(target_low) | u64::from(target_high) << 32;
                store(memory, address, &bytes)
            }
            GDS => {
                let range = gds_range(target_low, bytes.len(), gds)?;
                gds[range].copy_from_slice(&bytes);
                Ok(())
            }
            other => Err(format!("a DMA transfer to destination {other}")),
        };
    }
    let stays = command & TARGET_STAYS != 0;
    let words = bytes.as_chunks::<4>().0.iter().enumerate();
    for (index, word) in words {
        let register = target_low / 4 + if stays { 0 } else { index as u32 };
        registers
            .write(register, &[u32::from_le_bytes(*word)])
            .ok_or_else(|| format!("a DMA transfer to register {register:#x} outside the file"))?;
    }
    Ok(())
}

/// The GDS bytes at `offset` of `count`; an offset and count that leave the 64 KiB is named.
fn gds_range(offset: u32, count: usize, gds: &[u8]) -> Result<std::ops::Range<usize>, String> {
    let start = offset as usize;
    let end = start
        .checked_add(count)
        .filter(|end| *end <= gds.len())
        .ok_or_else(|| format!("a DMA transfer of {count} bytes at GDS {offset:#x} leaves it"))?;
    Ok(start..end)
}
