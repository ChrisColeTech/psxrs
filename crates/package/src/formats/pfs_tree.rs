//! Pure inner-PFS tree walk (docs/02 section 2.12): the inode table from block 1, the uroot
//! dirent ("flat_path_table"), then the "." / ".." name walk. Blocks arrive decompressed through
//! a closure so the walk is testable on synthetic trees; every inconsistency is an error.

use std::collections::HashMap;

use crate::constants::limits;
use crate::constants::pfs;
use crate::model::error::{Error, Reason};
use crate::model::pfs::{PfsFile, PfsInode};

/// One walked dirent: its inode, its type (2 file, 3 dir, 4 self, 5 parent), its name and its
/// entry size. A terminator dirent has inode 0 and an empty name.
pub struct RawDirent {
    pub inode: u32,
    pub kind: i32,
    pub name: String,
    pub entsize: usize,
}

/// The walked tree: inode records, files with full `/`-separated paths, and the walk's totals.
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
            state.start(&block, file)?;
        }
        state.scan_inodes(&block);
        let name_at = pfs::DIRENT_NAME_OFFSET as usize;
        if block[name_at..name_at + pfs::UROOT_MARKER.len()] == *pfs::UROOT_MARKER {
            state.uroot = true;
        }
        if state.uroot {
            state.scan_uroot(&block, file)?;
        }
        if !state.dinode && is_listing_start(&block) {
            state.dinode = true;
        }
        if state.dinode && state.scan_listing(&block, file)? {
            break;
        }
    }
    state.finish(file, num_blocks)
}

fn is_listing_start(block: &[u8]) -> bool {
    let dot_at = pfs::DIRENT_NAME_OFFSET as usize;
    let dotdot_at = pfs::DIRENT_NAME_OFFSET_DOTDOT as usize;
    block[dot_at] == b'.' && block[dotdot_at..dotdot_at + 2] == *b".."
}

fn le32(bytes: &[u8]) -> i32 {
    let mut raw = [0u8; 4];
    raw.copy_from_slice(bytes);
    i32::from_le_bytes(raw)
}

fn le64(bytes: &[u8]) -> i64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(bytes);
    i64::from_le_bytes(raw)
}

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
}

impl WalkState {
    fn start(&mut self, block: &[u8], file: &str) -> Result<(), Error> {
        let at = pfs::SUPERBLOCK_OFFSET_NDINODE as usize;
        let raw = le32(&block[at..at + 4]) as u32 as u64;
        if raw == 0 || raw > limits::MAX_INODE_COUNT as u64 {
            return Err(Error::new(
                file,
                pfs::SUPERBLOCK_OFFSET_NDINODE,
                "ndinode",
                Reason::FieldOutOfRange,
            ));
        }
        self.ndinode = raw;
        self.occupied = (self.ndinode * pfs::INODE_SIZE).div_ceil(pfs::BLOCK_SIZE);
        Ok(())
    }

    fn scan_inodes(&mut self, block: &[u8]) {
        if self.occupied == 0 {
            return;
        }
        let stride = pfs::INODE_SIZE as usize;
        let mut at = 0usize;
        while at + stride <= block.len() && self.inodes.len() < self.ndinode as usize {
            let mode = u16::from_le_bytes([block[at], block[at + 1]]);
            if mode == 0 {
                break;
            }
            self.inodes.push(PfsInode {
                mode,
                size: le64(&block[at + pfs::INODE_OFFSET_SIZE as usize..at + 16]),
                blocks: le32(&block[at + pfs::INODE_OFFSET_BLOCKS as usize..at + 100]) as u32,
                loc: le32(&block[at + pfs::INODE_OFFSET_LOC as usize..at + 104]) as u32,
            });
            at += stride;
        }
    }

    fn dirent(&self, block: &[u8], at: usize, file: &str) -> Result<RawDirent, Error> {
        let header = pfs::DIRENT_HEADER_SIZE as usize;
        if at + header > block.len() {
            return Err(Error::new(file, at as u64, "dirent", Reason::Truncated));
        }
        let inode = le32(&block[at + pfs::DIRENT_OFFSET_INO as usize..at + 4]);
        let kind = le32(&block[at + pfs::DIRENT_OFFSET_TYPE as usize..at + 8]);
        if inode == 0 {
            return Ok(RawDirent {
                inode: 0,
                kind,
                name: String::new(),
                entsize: 0,
            });
        }
        let namelen = le32(&block[at + pfs::DIRENT_OFFSET_NAMELEN as usize..at + 12]);
        let entsize = le32(&block[at + pfs::DIRENT_OFFSET_ENTSIZE as usize..at + 16]);
        let named = header + namelen.max(0) as usize;
        if namelen <= 0 || namelen as usize > limits::MAX_DIRENT_NAME || at + named > block.len() {
            return Err(Error::new(
                file,
                at as u64,
                "dirent name",
                Reason::FieldOutOfRange,
            ));
        }
        if entsize < named as i32
            || entsize > limits::MAX_DIRENT_ENTSIZE
            || entsize as usize > block.len() - at
        {
            return Err(Error::new(
                file,
                at as u64,
                "dirent size",
                Reason::FieldOutOfRange,
            ));
        }
        let from = at + header;
        Ok(RawDirent {
            inode: u32::try_from(inode)
                .map_err(|_| Error::new(file, at as u64, "dirent ino", Reason::FieldOutOfRange))?,
            kind,
            name: String::from_utf8_lossy(&block[from..from + namelen as usize]).into_owned(),
            entsize: entsize as usize,
        })
    }

    fn scan_uroot(&mut self, block: &[u8], file: &str) -> Result<(), Error> {
        let mut at = 0usize;
        loop {
            let entry = self.dirent(block, at, file)?;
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

    /// Scans one block's dirents; returns whether every inode is now named.
    fn scan_listing(&mut self, block: &[u8], file: &str) -> Result<bool, Error> {
        let mut end = false;
        let mut at = 0usize;
        loop {
            let entry = self.dirent(block, at, file)?;
            if entry.inode == 0 {
                break;
            }
            if entry.kind == pfs::DIRENT_TYPE_SELF {
                self.current_dir = self.paths.get(&entry.inode).cloned().ok_or_else(|| {
                    Error::new(file, at as u64, "dirent parent", Reason::FieldOutOfRange)
                })?;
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
                if self.counter + 1 == self.ndinode {
                    end = true;
                }
            }
            at += entry.entsize;
        }
        Ok(end)
    }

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
            let inode = self
                .inodes
                .get(entry.inode as usize)
                .ok_or_else(|| Error::new(file, 0, "inode table", Reason::FieldOutOfRange))?;
            entry.size = inode.size;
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
