//! A trophy package's directory (`sce_sys/trophy/trophyNN.trp`): a big-endian header (magic,
//! entry count at 0x10, entry size at 0x14) followed by 0x40-byte entries, each a name of at
//! most 32 bytes and the entry's offset and size in the file. Only the directory is read here;
//! the icons (`ICON0.PNG`, `GRnnn.PNG`, `TROPnnn.PNG`) are plain files inside it.
//! reference-matched: AnyPS5-ps4 `core/libs/prx/libSceNpTrophy/Export.cpp:34-36,71-86`; checked
//! on the DUMPS folder titles' `trophy00.trp` (opt-in `PSXRS_DUMP_PS4_TRP`).

use crate::model::error::{Error, Reason};

pub const MAGIC: [u8; 4] = [0xdc, 0xa2, 0x4d, 0x00];
pub const HEADER_SIZE: usize = 0x60;
pub const ENTRY_SIZE: usize = 0x40;
const ENTRY_COUNT: usize = 0x10;
const ENTRY_SIZE_FIELD: usize = 0x14;
const NAME_SIZE: usize = 32;
/// Checked before the directory is read: real packages hold a few hundred entries.
pub const MAX_ENTRIES: u32 = 4096;

/// One file of a trophy package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrpEntry {
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn be64(bytes: &[u8], at: usize) -> u64 {
    (u64::from(be32(bytes, at)) << 32) | u64::from(be32(bytes, at + 4))
}

/// The number of directory entries the header declares, checked against the magic, the entry
/// size and the limit; the directory is the `count * ENTRY_SIZE` bytes after the header.
pub fn entry_count(file: &str, header: &[u8]) -> Result<u32, Error> {
    if header.len() < HEADER_SIZE {
        return Err(Error::new(file, 0, "trp header", Reason::Truncated));
    }
    if header[..4] != MAGIC {
        let found = [header[0], header[1], header[2], header[3]];
        let expected = MAGIC;
        let reason = Reason::BadMagic { expected, found };
        return Err(Error::new(file, 0, "trp magic", reason));
    }
    let count = be32(header, ENTRY_COUNT);
    if be32(header, ENTRY_SIZE_FIELD) as usize != ENTRY_SIZE || count > MAX_ENTRIES {
        let at = ENTRY_COUNT as u64;
        return Err(Error::new(file, at, "trp entries", Reason::FieldOutOfRange));
    }
    Ok(count)
}

/// Parses the directory bytes that follow the header. Every entry must lie inside the file.
pub fn entries(file: &str, directory: &[u8], file_size: u64) -> Result<Vec<TrpEntry>, Error> {
    if !directory.len().is_multiple_of(ENTRY_SIZE) {
        let at = HEADER_SIZE as u64;
        return Err(Error::new(file, at, "trp entries", Reason::Truncated));
    }
    let mut out = Vec::with_capacity(directory.len() / ENTRY_SIZE);
    for (index, entry) in directory.as_chunks::<ENTRY_SIZE>().0.iter().enumerate() {
        let at = (HEADER_SIZE + index * ENTRY_SIZE) as u64;
        let length = entry[..NAME_SIZE]
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(NAME_SIZE);
        let name = std::str::from_utf8(&entry[..length])
            .map_err(|_| Error::new(file, at, "trp entry name", Reason::UnsafePath))?;
        let (offset, size) = (be64(entry, NAME_SIZE), be64(entry, NAME_SIZE + 8));
        if offset.checked_add(size).is_none_or(|end| end > file_size) {
            return Err(Error::new(file, at, name, Reason::FieldOutOfRange));
        }
        out.push(TrpEntry {
            name: name.to_owned(),
            offset,
            size,
        });
    }
    Ok(out)
}
