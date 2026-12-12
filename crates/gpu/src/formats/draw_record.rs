//! One gfx7 draw kept with what it reads (`PSXRS_DIAG_DRAW_RECORD`, docs/waves/DEV5-FL.md),
//! as its file holds it, little-endian:
//!
//! | bytes | field |
//! |---|---|
//! | 8 | magic `PSXRSDR1` |
//! | 8 | the pixel program's hash |
//! | 4 | which draw of the program this is (1 for its first) |
//! | 4, 8, 4, 4 | the indices: 0 generated, 1 16-bit, 2 32-bit; their address; the first; 0 |
//! | 4, 4 | the draw's index count and instance count |
//! | 4 + 4n | the registers |
//! | 4 | the target count, then each target (`TargetImage`) |
//! | 4 | the blob count, then for each: 8 its guest address, 8 its length, its bytes |
//!
//! A target: 8 its guest address, 8 its stencil plane's (0 for none), 4 each its width,
//! height, format (Vulkan's number), levels, layers and its kind (bit 0 a depth target, bit 1
//! one the draw draws into), then level 0's texels (8 a length, the bytes) and its stencil
//! plane's.

use super::record_cursor::{Cursor, put_blobs};
use crate::constants::draw_record::DRAW_RECORD_MAGIC;
use crate::model::{Draw, Indices};

/// A render target as the device held it before the draw: level 0, tight rows.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TargetImage {
    pub address: u64,
    /// Where the console keeps its stencil plane, which a texture may read; 0 for none.
    pub plane: u64,
    pub width: u32,
    pub height: u32,
    pub format: i32,
    pub levels: u32,
    pub layers: u32,
    pub depth: bool,
    /// The draw draws into it (it may sample it too); otherwise it only samples it.
    pub drawn: bool,
    /// Its colour or depth texels; empty when the device could not read them.
    pub texels: Vec<u8>,
    /// A byte a texel; empty without a stencil plane.
    pub stencil: Vec<u8>,
}

/// A recorded draw.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrawRecord {
    pub pixel: u64,
    pub number: u32,
    pub draw: Draw,
    pub registers: Vec<u32>,
    pub targets: Vec<TargetImage>,
    /// Guest memory by address, in rising order, none overlapping.
    pub blobs: Vec<(u64, Vec<u8>)>,
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(bytes);
}

impl TargetImage {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.address.to_le_bytes());
        out.extend_from_slice(&self.plane.to_le_bytes());
        let words = [
            self.width,
            self.height,
            self.format as u32,
            self.levels,
            self.layers,
            u32::from(self.depth) | u32::from(self.drawn) << 1,
        ];
        words
            .iter()
            .for_each(|word| out.extend_from_slice(&word.to_le_bytes()));
        put_bytes(out, &self.texels);
        put_bytes(out, &self.stencil);
    }

    fn take(cursor: &mut Cursor<'_>) -> Result<Self, String> {
        let address = cursor.long("target address")?;
        let plane = cursor.long("target stencil plane")?;
        let [width, height, format, levels, layers, kind] = cursor.words("target shape")?;
        Ok(Self {
            address,
            plane,
            width,
            height,
            format: format as i32,
            levels,
            layers,
            depth: kind & 1 != 0,
            drawn: kind & 2 != 0,
            texels: cursor.bytes_of("target texels")?,
            stencil: cursor.bytes_of("target stencil")?,
        })
    }
}

impl DrawRecord {
    /// The record as its file holds it.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(DRAW_RECORD_MAGIC);
        out.extend_from_slice(&self.pixel.to_le_bytes());
        out.extend_from_slice(&self.number.to_le_bytes());
        let (kind, address, first) = match self.draw.indices {
            Indices::Generated => (0u32, 0, 0),
            Indices::Buffer {
                address,
                wide,
                first,
            } => (1 + u32::from(wide), address, first),
        };
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&address.to_le_bytes());
        let words = [first, 0, self.draw.count, self.draw.instances];
        let registers = [self.registers.len() as u32];
        let words = words.iter().chain(&registers).chain(&self.registers);
        words.for_each(|word| out.extend_from_slice(&word.to_le_bytes()));
        out.extend_from_slice(&(self.targets.len() as u32).to_le_bytes());
        self.targets.iter().for_each(|target| target.put(&mut out));
        put_blobs(&mut out, &self.blobs);
        out
    }

    /// A record read back, or what is wrong with it (the byte and the field).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut cursor = Cursor::new(bytes, "a draw record");
        if cursor.take(8, "magic")? != DRAW_RECORD_MAGIC {
            return Err("a draw record at byte 0x0, field magic: not PSXRSDR1".into());
        }
        let pixel = cursor.long("pixel hash")?;
        let number = cursor.word("number")?;
        let kind = cursor.word("index kind")?;
        let address = cursor.long("index address")?;
        let [first, _, count, instances] = cursor.words("draw")?;
        let indices = match kind {
            0 => Indices::Generated,
            1 | 2 => Indices::Buffer {
                address,
                wide: kind == 2,
                first,
            },
            other => return Err(format!("a draw record's index kind {other}: not 0, 1 or 2")),
        };
        let length = cursor.word("register count")? as usize;
        let registers = (0..length)
            .map(|_| cursor.word("registers"))
            .collect::<Result<_, _>>()?;
        let targets = cursor.word("target count")?;
        let targets = (0..targets)
            .map(|_| TargetImage::take(&mut cursor))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            pixel,
            number,
            draw: Draw {
                indices,
                count,
                instances,
            },
            registers,
            targets,
            blobs: cursor.blobs()?,
        })
    }
}

#[cfg(test)]
#[path = "tests/draw_record.rs"]
mod tests;
