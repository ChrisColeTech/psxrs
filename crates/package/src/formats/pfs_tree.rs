//! Pure inner-PFS tree walk (docs/02 section 2.12): the uroot dirent ("flat_path_table"), then
//! the "." / ".." name walk over the decompressed blocks. The inode table scan and dirent records
//! live in their own format files; blocks arrive through a closure so the walk is testable.

use std::collections::HashMap;

use crate::constants::limits;
use crate::constants::pfs;
use crate::formats::{dirent, inode};
use crate::model::error::{Error, Reason};
use crate::model::pfs::{PfsFile, PfsInode};

/// The walked tree: inode records, files with full `/`-separated paths, and the walk's totals.
#[derive(Debug)]
pub struct Tree {
    pub inodes: Vec<PfsInode>,
    pub files: Vec<PfsFile>,
    pub ndinode: u64,
    pub root_inode: u32,
}

/// Walks `num_blocks` tree blocks. `decompress` returns a block's full 0x10000 bytes or an error.
pub fn walk(
    file: &str,
    num_blocks: u64,
    decompress: &mut dyn FnMut(u64) -> Result<Vec<u8>, Error>,
) -> Result<Tree, Error> {
    let mut state = WalkState::default();
    for index in 0..num_blocks {
        let block = decompress(index)?;
        if block.len() != limits::TREE_BLOCK_SIZE {
            return Err(Error::new(
                file,
                index * pfs::BLOCK_SIZE,
                "tree block",
                Reason::Truncated,
            ));
        }
        if index == 0 {
            state.ndinode = inode::superblock_ndinode(&block, file)?;
            state.occupied = inode::occupied_blocks(state.ndinode);
        } else if state.inodes.len() < state.ndinode as usize {
            inode::scan(&block, &mut state.inodes, state.ndinode as usize);
        }
        if uroot_marker_at(&block) {
            state.uroot = true;
        }
        // The scans' errors give offsets in the block; the tree's offset is what names it.
        let in_tree = |error: Error| Error {
            offset: index * pfs::BLOCK_SIZE + error.offset,
            ..error
        };
        if state.uroot {
            state.scan_uroot(&block, file).map_err(in_tree)?;
        }
        if !state.dinode && is_listing_start(&block) {
            state.dinode = true;
        }
        if state.dinode && state.scan_listing(&block, index, file).map_err(in_tree)? {
            break;
        }
    }
    state.finish(file, num_blocks)
}

fn uroot_marker_at(block: &[u8]) -> bool {
    let at = pfs::DIRENT_NAME_OFFSET as usize;
    block[at..at + pfs::UROOT_MARKER.len()] == *pfs::UROOT_MARKER
}

fn is_listing_start(block: &[u8]) -> bool {
    let dot_at = pfs::DIRENT_NAME_OFFSET as usize;
    let dotdot_at = pfs::DIRENT_NAME_OFFSET_DOTDOT as usize;
    block[dot_at] == b'.' && block[dotdot_at..dotdot_at + 2] == *b".."
}

/// The walk's progress across blocks: the inode table, the name-to-path map and the counters.
#[derive(Default)]
struct WalkState {
    inodes: Vec<PfsInode>,
    files: Vec<PfsFile>,
    paths: HashMap<u32, String>,
    ndinode: u64,
    occupied: u64,
    counter: u64,
    uroot: bool,
    dinode: bool,
    root_inode: Option<u32>,
    current_dir: String,
    current_inode: u32,
}

impl WalkState {
    /// The uroot listing: count its named dirents; the count is the root inode.
    fn scan_uroot(&mut self, block: &[u8], file: &str) -> Result<(), Error> {
        let mut at = 0usize;
        loop {
            let entry = dirent::read(block, at, file)?;
            if entry.inode != 0 {
                self.counter += 1;
                at += entry.entsize;
                continue;
            }
            self.root_inode = Some(self.counter as u32);
            self.paths.insert(self.counter as u32, String::new());
            self.uroot = false;
            return Ok(());
        }
    }

    /// The name walk: "." resets the current directory, entries join it, files are recorded.
    /// Returns whether every claimed inode is now named. Block `index` ends at inode 0 or full.
    fn scan_listing(&mut self, block: &[u8], index: u64, file: &str) -> Result<bool, Error> {
        let mut end = false;
        let mut at = 0usize;
        while !dirent::at_block_end(block, at, file)? {
            let entry = dirent::read(block, at, file)?;
            if entry.inode == 0 {
                break;
            }
            if entry.kind == pfs::DIRENT_TYPE_SELF {
                self.current_dir = self.paths.get(&entry.inode).cloned().ok_or_else(|| {
                    Error::new(file, at as u64, "dirent parent", Reason::FieldOutOfRange)
                })?;
                self.current_inode = entry.inode;
            } else if at == 0 && !self.continues(index) {
                let reason = Reason::FieldOutOfRange;
                return Err(Error::new(file, 0, "directory block", reason));
            }
            let path = join(&self.current_dir, &entry.name);
            self.paths.insert(entry.inode, path.clone());
            if entry.kind == pfs::DIRENT_TYPE_FILE {
                self.files.push(PfsFile {
                    path,
                    inode: entry.inode,
                    size: 0,
                });
            }
            if entry.kind == pfs::DIRENT_TYPE_FILE || entry.kind == pfs::DIRENT_TYPE_DIR {
                self.counter += 1;
                if self.counter + 1 > self.ndinode {
                    let reason = Reason::FieldOutOfRange;
                    return Err(Error::new(file, at as u64, "dirent count", reason));
                }
                end = self.counter + 1 == self.ndinode;
            }
            at += entry.entsize;
        }
        Ok(end)
    }

    /// Whether block `index` is a later block of the current directory: inside both the block
    /// count and the size that its own inode gives.
    fn continues(&self, index: u64) -> bool {
        let inode = self.inodes.get(self.current_inode as usize);
        inode.is_some_and(|dir| {
            let part = index.saturating_sub(u64::from(dir.loc));
            let sized = u64::try_from(dir.size).map_or(0, |size| size.div_ceil(pfs::BLOCK_SIZE));
            part > 0 && part < u64::from(dir.blocks).min(sized)
        })
    }

    /// The walk must have found the uroot and named all but one inode (the image root).
    fn finish(self, file: &str, num_blocks: u64) -> Result<Tree, Error> {
        let root = self
            .root_inode
            .ok_or_else(|| Error::new(file, 0, "inner pfs", Reason::NotASource))?;
        if self.counter + 1 != self.ndinode {
            return Err(Error::new(
                file,
                num_blocks * pfs::BLOCK_SIZE,
                "dirent walk",
                Reason::Truncated,
            ));
        }
        let mut files = self.files;
        for entry in &mut files {
            let source = self
                .inodes
                .get(entry.inode as usize)
                .ok_or_else(|| Error::new(file, 0, "inode table", Reason::FieldOutOfRange))?;
            entry.size = source.size;
        }
        Ok(Tree {
            inodes: self.inodes,
            files,
            ndinode: self.ndinode,
            root_inode: root,
        })
    }
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}
