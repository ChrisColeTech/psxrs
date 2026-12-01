//! GNF texture files as the titles ship them: `GNF `, the header's size after its first 8
//! bytes, a version byte, the count of T#s, the log2 alignment, the size of header and data,
//! then one 32-byte T# each from byte 16. In a file a T#'s first word is its data's offset
//! behind the header in bytes (not units of 256, as in memory), its last the data's size.

#![allow(dead_code)]

use gpu::model::descriptors::Texture;

pub const MAGIC: &[u8; 4] = b"GNF ";
const TEXTURES: usize = 16;
/// The most a header takes: 255 T#s.
pub const LARGEST_HEADER: usize = TEXTURES + 255 * 32;

pub struct Entry {
    pub texture: Texture,
    pub words: [u32; 8],
    /// Where its data starts after the header, and the data's size.
    pub offset: u64,
    pub bytes: u64,
}

pub struct Gnf {
    pub header: usize,
    pub entries: Vec<Entry>,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at + 4)?;
    bytes.try_into().ok().map(u32::from_le_bytes)
}

/// The GNF header `bytes` start with; `None` when they do not.
pub fn read(bytes: &[u8]) -> Option<Gnf> {
    let size = word(bytes, 4)? as usize;
    let [version, count, alignment, _] = word(bytes, 8)?.to_le_bytes();
    let header = size + 8;
    let table = TEXTURES + usize::from(count) * 32;
    // Version 1 ends with its table; version 2 is padded to a whole 256 bytes.
    let whole = match version {
        1 => header == table,
        2 => header.is_multiple_of(256) && table <= header && header <= 1 << 16,
        _ => false,
    };
    if !bytes.starts_with(MAGIC) || count == 0 || !whole {
        return None;
    }
    if !(8..=16).contains(&alignment) {
        return None;
    }
    let everything = u64::from(word(bytes, 12)?);
    let mut entries = Vec::new();
    for index in 0..usize::from(count) {
        let mut words = [0; 8];
        for (place, slot) in words.iter_mut().enumerate() {
            *slot = word(bytes, TEXTURES + index * 32 + place * 4)?;
        }
        let (offset, size) = (u64::from(words[0]), u64::from(words[7]));
        // The bits a T# does not use, and word 6 in every loose file, are zero, and the data
        // lies inside the whole. Bytes of a compressed file that look like a header fail here.
        let unused = words[4] >> 27 | words[5] >> 26 | words[6];
        let inside = header as u64 + offset + size <= everything;
        if words[3] >> 28 < 8 || unused != 0 || (index == 0 && offset != 0) || !inside {
            return None;
        }
        entries.push(Entry {
            texture: Texture::from_words(words),
            words,
            offset,
            bytes: size,
        });
    }
    Some(Gnf { header, entries })
}
