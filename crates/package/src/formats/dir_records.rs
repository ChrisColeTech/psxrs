//! The directory records a PFS directory block holds (docs/02 section 2.10): u32 {ino, kind,
//! namelen, recsize} then the name bytes; kinds 2 file, 3 dir. All-zero bytes pad to the next
//! block boundary. Every inconsistency is an error; no guessed entries.

use crate::constants::pfs;
use crate::model::error::{Error, Reason};

/// One directory record read and bounds-checked.
pub struct DirRecord {
    pub ino: u32,
    /// 2 file, 3 dir (`constants::pfs::DIRENT_TYPE_FILE` / `DIRENT_TYPE_DIR`).
    pub kind: u32,
    pub name: Vec<u8>,
}

fn u32_at(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]])
}

/// Reads every record of one directory's bytes, skipping block padding. `block_size` is the
/// directory block size the owning superblock declares.
pub fn read_dir(
    file: &str,
    at: u64,
    buf: &[u8],
    block_size: usize,
) -> Result<Vec<DirRecord>, Error> {
    let mut records = Vec::new();
    let mut pos = 0usize;
    while pos < buf.len() {
        if buf.len() - pos < 16 {
            if buf[pos..].iter().all(|&byte| byte == 0) {
                break;
            }
            return Err(Error::new(
                file,
                at + pos as u64,
                "directory record",
                Reason::Truncated,
            ));
        }
        let (ino, kind) = (u32_at(buf, pos), u32_at(buf, pos + 4));
        let (namelen, recsize) = (
            u32_at(buf, pos + 8) as usize,
            u32_at(buf, pos + 12) as usize,
        );
        if ino == 0 && kind == 0 && namelen == 0 && recsize == 0 {
            let skip = (block_size - pos % block_size).min(buf.len() - pos);
            pos += skip;
            continue;
        }
        if !(16..=pfs::MAX_DIR_RECORD_SIZE).contains(&recsize)
            || namelen > recsize - 16
            || recsize > buf.len() - pos
        {
            return Err(Error::new(
                file,
                at + pos as u64,
                "directory record",
                Reason::FieldOutOfRange,
            ));
        }
        let name = buf[pos + 16..pos + 16 + namelen]
            .split(|&byte| byte == 0)
            .next()
            .unwrap_or(&[]);
        if name.is_empty() {
            return Err(Error::new(
                file,
                at + pos as u64,
                "directory record name",
                Reason::FieldOutOfRange,
            ));
        }
        records.push(DirRecord {
            ino,
            kind,
            name: name.to_vec(),
        });
        pos += recsize;
    }
    Ok(records)
}
