//! Reading a PS4 package in place for a running title: one open inner file read by position, a
//! 64 KiB PFS block at a time (never the whole file), and the plain metadata entries a title
//! finds under `sce_sys` (`param.sfo`, `playgo-chunk.dat`), which live in the entry table, not in
//! the inner tree.

use std::fs::File;
use std::sync::Arc;

use crate::constants::{cnt_ids, pfs};
use crate::formats::block_range::{self, BlockCache, Blocked};
use crate::formats::cnt;
use crate::model::error::{Error, Reason};
use crate::model::pfs::PfsInode;
use crate::services::{Pkg4, pkg_io, pkg_read};

/// One open inner file of a package.
pub struct Pkg4Reader {
    package: Arc<Pkg4>,
    handle: File,
    inode: PfsInode,
    name: String,
    cache: BlockCache,
}

impl Pkg4Reader {
    /// Opens the inner file at `name`; `None` when the package's tree holds no such file.
    pub fn open(package: &Arc<Pkg4>, name: &str) -> Result<Option<Self>, Error> {
        let Some(inode) = package.inode(name)? else {
            return Ok(None);
        };
        pkg_read::check(package.path(), &package.source(), &inode, name)?;
        Ok(Some(Self {
            package: Arc::clone(package),
            handle: package.handle()?,
            inode,
            name: name.to_owned(),
            cache: BlockCache::default(),
        }))
    }

    /// The file's size in bytes.
    pub fn size(&self) -> u64 {
        self.inode.size.max(0) as u64
    }

    /// Fills `out` from byte `offset` and returns the count (short only at the file's end).
    pub fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize, Error> {
        let (package, handle, inode, name) =
            (&self.package, &mut self.handle, &self.inode, &self.name);
        let file = Blocked {
            file: package.path(),
            field: name,
            size: inode.size.max(0) as u64,
            block_size: pfs::BLOCK_SIZE,
        };
        block_range::read(file, offset, out, &mut self.cache, &mut |block| {
            pkg_read::read_block(
                handle,
                package.path(),
                &package.source(),
                inode,
                block,
                name,
            )
        })
    }
}

impl Pkg4 {
    /// The bytes of the metadata entry with the well-known id `id`: `None` when the package has
    /// no such entry. An encrypted entry is refused by name, never returned as it is stored.
    pub fn metadata(&self, id: u32) -> Result<Option<Vec<u8>>, Error> {
        let Some(entry) = cnt::entry_by_id(self.entries(), id) else {
            return Ok(None);
        };
        let name = cnt_ids::well_known_name(id);
        if entry.flags1 & cnt_ids::ENTRY_FLAG_ENCRYPTED != 0 {
            return Err(Error::new(
                self.path(),
                u64::from(entry.offset),
                name,
                Reason::Unsupported("encrypted metadata entry"),
            ));
        }
        let mut handle = self.handle()?;
        pkg_io::read_vec(
            &mut handle,
            self.path(),
            u64::from(entry.offset),
            entry.size as usize,
            name,
        )
        .map(Some)
    }
}
