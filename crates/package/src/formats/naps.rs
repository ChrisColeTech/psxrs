//! Pure `naps_pkg_layout.dat` parsing (docs/02 section 2.10): the packed header counts, the
//! file-offset table, and the two candidate placements of the CblockInfo table. The placement
//! whose blocks cover the image exactly wins; two that fit are an error (checked by the walk).

use crate::constants::naps;
use crate::formats::naps_cblock;
use crate::model::error::{Error, Reason};
use crate::model::naps::{Candidate, Counts, FileOffset};

/// A parsed layout: the counts, the file-offset table sorted by offset, and the placements that
/// passed the structural checks.
#[derive(Clone, Debug)]
pub struct Layout {
    pub counts: Counts,
    pub file_offsets: Vec<FileOffset>,
    pub candidates: Vec<Candidate>,
}

impl Layout {
    /// Parses the layout from the file's bytes. Sizes are checked before anything is allocated.
    pub fn parse(blob: &[u8]) -> Result<Layout, Error> {
        let counts = decode_header(blob)?;
        let offsets_at = naps::HEADER_SIZE
            + counts.outer_blocks as usize * naps::OUTER_DIGEST_STRIDE
            + counts.shuffle as usize * naps::SHUFFLE_STRIDE;
        let mut file_offsets = Vec::new();
        for index in 0..counts.files as usize {
            let at = offsets_at + index * naps::FILE_OFFSET_STRIDE;
            let record = blob.get(at..at + naps::FILE_OFFSET_STRIDE).ok_or_else(|| {
                Error::new(
                    "naps_pkg_layout.dat",
                    at as u64,
                    "file-offset table",
                    Reason::Truncated,
                )
            })?;
            let mut offset = 0u64;
            for (shift, byte) in record[..5].iter().enumerate() {
                offset |= u64::from(*byte) << (8 * shift);
            }
            file_offsets.push(FileOffset {
                kind: record[5],
                offset,
            });
        }
        // The u2c table ends on an 8-byte boundary. Where it starts differs between packages:
        // some pad the file-offset table to 16 bytes, others start u2c right after it. Both
        // placements are tried; only the walk can tell them apart.
        let offsets_end = offsets_at + counts.files as usize * naps::FILE_OFFSET_STRIDE;
        let mut starts: Vec<usize> = [offsets_end.next_multiple_of(16), offsets_end]
            .iter()
            .map(|&u2c_at| (u2c_at + counts.u2c_count() * naps::U2C_STRIDE).next_multiple_of(8))
            .collect();
        starts.sort();
        starts.dedup();
        let image_size = u64::from(counts.outer_blocks) * naps::OUTER_BLOCK_SIZE;
        let mut candidates = Vec::new();
        for start in starts {
            if let Ok(cblocks) =
                naps_cblock::read_table(blob, start, counts.cblock_infos as usize, image_size)
            {
                candidates.push(Candidate { start, cblocks });
            }
        }
        if candidates.is_empty() {
            return Err(Error::new(
                "naps_pkg_layout.dat",
                offsets_end as u64,
                "CblockInfo table",
                Reason::FieldOutOfRange,
            ));
        }
        // Stable, so entries sharing an offset keep their table order.
        file_offsets.sort_by_key(|file| file.offset);
        Ok(Layout {
            counts,
            file_offsets,
            candidates,
        })
    }

    /// The logical size of the inner image: the last mount-kind entry.
    pub fn mount_size(&self) -> u64 {
        self.file_offsets
            .iter()
            .rev()
            .find(|file| file.kind == naps::KIND_MOUNT)
            .map_or(0, |file| file.offset)
    }

    /// The first file boundary after `cur`, or `mount` when there is none.
    pub fn next_boundary(&self, cur: u64, mount: u64) -> u64 {
        let at = self.file_offsets.partition_point(|file| file.offset <= cur);
        self.file_offsets
            .get(at)
            .map_or(mount, |file| file.offset.min(mount))
    }

    /// The first entry at or after `offset`, in table order among equal offsets.
    pub fn first_at_or_after(&self, offset: u64) -> Option<FileOffset> {
        let at = self
            .file_offsets
            .partition_point(|file| file.offset < offset);
        self.file_offsets.get(at).copied()
    }
}

/// Unpacks the 16-byte header: two little-endian words of packed counts.
pub fn decode_header(blob: &[u8]) -> Result<Counts, Error> {
    let header = blob
        .get(..naps::HEADER_SIZE)
        .ok_or_else(|| Error::new("naps_pkg_layout.dat", 0, "header", Reason::Truncated))?;
    let mut w0 = [0u8; 8];
    w0.copy_from_slice(&header[0..8]);
    let mut w1 = [0u8; 8];
    w1.copy_from_slice(&header[8..16]);
    let w0 = u64::from_le_bytes(w0);
    let w1 = u64::from_le_bytes(w1);
    Ok(Counts {
        files: ((w0 & 0xFF_FFFF) as u32) + 1,
        compression_type: ((w0 >> 24) & 3) as u8,
        keys: ((w0 >> 26) & 3) as u32 + 1,
        shuffle: ((w0 >> 28) & 0xF) as u32,
        ublocks: ((w0 >> 32) & 0xFF_FFFF) as u32,
        outer_blocks: (w1 & 0xFF_FFFF) as u32,
        cblock_infos: ((w1 >> 24) & 0xFF_FFFF) as u32 + 2,
    })
}
