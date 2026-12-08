//! The constant engine's packets that move data, and the constant RAM they work on. Every
//! field is checked; a bit the documents leave reserved stops the run when it is set.
//! Documented: AMD's Southern Islands programming guide, 2.3.1 (dump: byte offset, word count,
//! address), 2.3.3 (indirect buffer), 2.3.4 (load: address, word count, byte offset, all in
//! units of 32 bytes), 2.3.8 (write: byte offset, words).
//! reference-matched: the RAM's 48 KB, zero until written and never reset between submits
//! (shadPS4Plus `liverpool.cpp:52`, `liverpool.h:205-221`; AnyPS5 and rps5e have 0x3000 words).

use os::GuestAccess;

use super::memory::store;
use crate::constants::opcodes::CONSTANT_RAM_BYTES;
use crate::formats::pm4;
use crate::services::measured::{Span, spent};

/// A load's address, offset and size are whole units of this many bytes.
const LOAD_UNIT: u32 = 32;

pub(super) struct ConstantRam(Vec<u8>);

/// The body's words, which must be exactly this many.
pub(super) fn exactly<const N: usize>(body: &[u32]) -> Result<[u32; N], String> {
    body.try_into()
        .map_err(|_| format!("the packet has {} words, not {N}", body.len()))
}

/// A field's value; the bits above its `bits` are reserved.
fn field(word: u32, bits: u32, what: &str) -> Result<u32, String> {
    match word >> bits {
        0 => Ok(word),
        _ => Err(format!("{what} word {word:#x} has reserved bits set")),
    }
}

fn aligned(value: u32, unit: u32, what: &str) -> Result<u32, String> {
    match value % unit {
        0 => Ok(value),
        _ => Err(format!("{what} {value:#x} is not a multiple of {unit}")),
    }
}

fn address(low: u32, high: u32) -> u64 {
    u64::from(low) | u64::from(high) << 32
}

impl ConstantRam {
    pub fn new() -> Self {
        Self(vec![0; CONSTANT_RAM_BYTES])
    }

    fn range(&mut self, offset: u32, bytes: usize) -> Result<&mut [u8], String> {
        let start = offset as usize;
        self.0.get_mut(start..start + bytes).ok_or_else(|| {
            format!("{bytes} bytes at {offset:#x} leave the {CONSTANT_RAM_BYTES:#x}-byte RAM")
        })
    }

    /// `IT_WRITE_CONST_RAM`: the words after the offset go to the RAM.
    pub fn write(&mut self, body: &[u32]) -> Result<(), String> {
        let (first, values) = body.split_first().ok_or("the packet is empty")?;
        let offset = aligned(field(*first, 16, "offset")?, 4, "offset")?;
        let target = self.range(offset, values.len() * 4)?;
        for (place, value) in target.as_chunks_mut::<4>().0.iter_mut().zip(values) {
            *place = value.to_le_bytes();
        }
        Ok(())
    }

    /// `IT_DUMP_CONST_RAM`: words of the RAM go to memory; none is a count of zero.
    pub fn dump(&mut self, body: &[u32], memory: &dyn GuestAccess) -> Result<(), String> {
        let [offset, count, low, high] = exactly(body)?;
        let offset = aligned(field(offset, 16, "offset")?, 4, "offset")?;
        let bytes = field(count, 15, "count")? as usize * 4;
        let target = address(aligned(low, 4, "address")?, high);
        let source = self.range(offset, bytes)?;
        match bytes {
            0 => Ok(()),
            _ => store(memory, target, source),
        }
    }

    /// `IT_LOAD_CONST_RAM`: words of memory go to the RAM.
    pub fn load(&mut self, body: &[u32], memory: &dyn GuestAccess) -> Result<(), String> {
        let [low, high, count, offset] = exactly(body)?;
        let source = address(aligned(low, LOAD_UNIT, "address")?, high);
        let count = aligned(field(count, 15, "count")?, LOAD_UNIT / 4, "count")?;
        let offset = aligned(field(offset, 16, "offset")?, LOAD_UNIT, "offset")?;
        let target = self.range(offset, count as usize * 4)?;
        if target.is_empty() {
            return Ok(());
        }
        // Read aside first: a read that fails part-way must not change the RAM.
        let mut bytes = vec![0u8; target.len()];
        let read = memory.read(source, &mut bytes);
        read.map_err(|error| error.to_string())?;
        target.copy_from_slice(&bytes);
        Ok(())
    }
}

/// `IT_INDIRECT_BUFFER_CNST`, and the draw stream's `IT_INDIRECT_BUFFER`, which has the same
/// layout (shadPS4Plus `liverpool.cpp`, `pm4_cmds.h:890-908`): the address and words of the
/// buffer the packet points at. The size is the low 20 bits of the third word; bit 20 chains
/// (which does not return, and is not run), and bits 21-31 carry the VMID and reserved bits,
/// which do not change the size.
pub(super) fn indirect(body: &[u32], memory: &dyn GuestAccess) -> Result<(u64, Vec<u32>), String> {
    let [low, high, size] = exactly(body)?;
    let address = address(
        aligned(low, 4, "address")?,
        field(high, 16, "upper address")?,
    );
    if size & (1 << 20) != 0 {
        return Err(format!("the indirect buffer at {address:#x} is chained"));
    }
    let count = size & 0x000f_ffff;
    let mut bytes = vec![0u8; count as usize * 4];
    if !bytes.is_empty() {
        let read = spent(Span::CommandReads, || memory.read(address, &mut bytes));
        read.map_err(|error| error.to_string())?;
    }
    let words = pm4::words(&bytes).map_err(|error| error.to_string())?;
    Ok((address, words))
}
