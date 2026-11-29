//! The inner image (`pfs_image.dat`) of a PS5 package (docs/02 section 2.10): its logical bytes
//! live in 256 KiB blocks — stored, Kraken-compressed or sparse — as the NAPS layout describes.
//! The read path is `inner::read`; the metadata tree is `inner::tree` and `inner::walk`.

pub mod blocks;
pub(crate) mod read;
pub mod tree;
pub mod walk;

use crate::constants::pfs;
use crate::formats::naps::Layout;
use crate::model::error::{Error, Reason};
use crate::model::inner::InnerFile;
use crate::model::naps::{BlockStats, UBlock};

/// One opened inner image: the resolved block list, ready to decode through a reader.
pub struct InnerImage {
    pub(crate) blocks: Vec<UBlock>,
    /// Sorted logical offsets of the NAPS file boundaries.
    pub(crate) file_offsets: Vec<u64>,
    pub(crate) mount: u64,
    pub(crate) stats: BlockStats,
}

impl InnerImage {
    #[cfg(test)]
    pub(crate) fn test_image(blocks: Vec<UBlock>, mount: u64) -> Self {
        Self {
            blocks,
            file_offsets: Vec::new(),
            mount,
            stats: BlockStats::default(),
        }
    }

    /// Resolves the image over the outer file's size from the NAPS layout. Exactly one
    /// CblockInfo placement must cover the mount size; two that fit are an error, and so is
    /// none.
    pub fn open(file: &str, layout: &Layout, image_size: u64) -> Result<InnerImage, Error> {
        let mount = layout.mount_size();
        if mount == 0 {
            return Err(Error::new(
                file,
                0,
                "NAPS mount size",
                Reason::FieldOutOfRange,
            ));
        }
        let mut walks = Vec::new();
        let mut problems = Vec::new();
        for candidate in &layout.candidates {
            match blocks::walk_blocks(file, layout, &candidate.cblocks, mount) {
                Ok((list, stats)) => walks.push((candidate.start, list, stats)),
                Err(error) => problems.push(format!("at {:#x}: {error}", candidate.start)),
            }
        }
        if walks.len() > 1 {
            return Err(Error::new(
                file,
                0,
                "NAPS CblockInfo table",
                Reason::UnsupportedFeature(
                    "two CblockInfo placements both map the whole image; refusing to guess"
                        .to_string(),
                ),
            ));
        }
        let Some((_, list, stats)) = walks.pop() else {
            return Err(Error::new(
                file,
                0,
                "NAPS CblockInfo table",
                Reason::UnsupportedFeature(problems.join("; ")),
            ));
        };
        for block in &list {
            if block.on_disk.saturating_add(u64::from(block.comp)) > image_size {
                return Err(Error::new(
                    file,
                    block.on_disk,
                    "inner block",
                    Reason::FieldOutOfRange,
                ));
            }
        }
        let file_offsets = layout.file_offsets.iter().map(|e| e.offset).collect();
        Ok(InnerImage {
            blocks: list,
            file_offsets,
            mount,
            stats,
        })
    }

    /// The block counters of the resolved walk.
    pub fn stats(&self) -> BlockStats {
        self.stats
    }

    /// The logical size of the image: the NAPS mount size.
    pub fn mount(&self) -> u64 {
        self.mount
    }

    /// The resolved block count.
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// Resolved blocks, exposed read-only for package diagnostics and bounded schedulers.
    pub fn blocks(&self) -> &[UBlock] {
        &self.blocks
    }

    /// Lists the regular files under uroot: the metadata after the last file boundary is
    /// decoded once, its superblock found against the mount size, and the directories walked.
    pub fn files(&self, read_block: &mut read::ReadBlock<'_>) -> Result<Vec<InnerFile>, Error> {
        let file = "pfs_image.dat";
        let meta_base = self
            .file_offsets
            .iter()
            .copied()
            .filter(|&at| at > 0 && at < self.mount)
            .max()
            .unwrap_or(0);
        let first = self
            .blocks
            .partition_point(|block| block.logical + u64::from(block.uncomp) <= meta_base);
        let tail_base = self
            .blocks
            .get(first)
            .map(|block| block.logical)
            .ok_or_else(|| Error::new(file, meta_base, "metadata tail", Reason::Truncated))?;
        let tail_len = self.mount - tail_base;
        if tail_len > pfs::MAX_INNER_TAIL {
            return Err(Error::new(
                file,
                tail_base,
                "metadata tail",
                Reason::FieldOutOfRange,
            ));
        }
        let mut tail = vec![0u8; tail_len as usize];
        self.read_at(tail_base, &mut tail, read_block)?;
        let superblock_at = tree::find_superblock(&tail, self.mount)
            .ok_or_else(|| Error::new(file, tail_base, "inner superblock", Reason::NotASource))?;
        let inner_tree = tree::parse_tree(file, &tail, superblock_at, tail_base)?;
        walk::walk_dirs(file, &inner_tree, &tail, self.mount, &mut |logical, buf| {
            self.read_at(logical, buf, read_block)
        })
    }
}
