//! The PS5 fake-package service (docs/02 section 2.10): opens a `.pkg` by its bytes, reads the
//! FIH and its embedded CNT, resolves the outer PFS and the inner image over the NAPS layout,
//! and reports the `Game` and the file list. Reads happen in place; nothing is extracted.

use std::fs::File;
use std::path::Path;

use crate::constants::naps;
use crate::formats::inner::InnerImage;
use crate::formats::naps as naps_format;
use crate::model::error::{Error, Reason};
use crate::model::game::Game;
use crate::model::inner::InnerFile;
use crate::model::naps::BlockStats;
use crate::model::pfs_outer::OuterFileMap;
use crate::services::{outer_read, pkg5_census, pkg5_open, pkg5_outer, pkg5_parallel};

/// An opened PS5 package.
pub struct Pkg5 {
    path: String,
    game: Game,
    files: Vec<InnerFile>,
    image: InnerImage,
    image_map: OuterFileMap,
    pfs_offset: u64,
}

impl Pkg5 {
    /// Opens and fully validates a package: FIH, CNT, `param.json`, outer PFS, NAPS layout and
    /// the inner tree. Every failure names the file, the offset and the field.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let name = path.display().to_string();
        let mut handle =
            File::open(path).map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?;
        let len = handle
            .metadata()
            .map_err(|_| Error::new(&name, 0, "file", Reason::NotASource))?
            .len();

        let (fih_header, cnt) = pkg5_open::read_cnt(&mut handle, &name, len)?;
        let game = pkg5_open::probe_game(&mut handle, &name, &cnt)?;

        let (superblock, inodes) = pkg5_outer::open_outer(&mut handle, &name, &fih_header)?;
        let image_map = pkg5_outer::find_outer_file(
            &mut handle,
            &name,
            &fih_header,
            &superblock,
            &inodes,
            "pfs_image.dat",
        )?
        .ok_or_else(|| Error::new(&name, 0, "pfs_image.dat", Reason::NotASource))?;
        let naps_map = pkg5_outer::find_outer_file(
            &mut handle,
            &name,
            &fih_header,
            &superblock,
            &inodes,
            "naps_pkg_layout.dat",
        )?
        .ok_or_else(|| Error::new(&name, 0, "naps_pkg_layout.dat", Reason::NotASource))?;
        let image = open_inner(
            &mut handle,
            &name,
            fih_header.pfs_offset,
            &naps_map,
            &image_map,
        )?;
        drop(handle);

        let mut opened = Self {
            path: name,
            game,
            files: Vec::new(),
            image,
            image_map,
            pfs_offset: fih_header.pfs_offset,
        };
        let mut tree_handle = File::open(path)
            .map_err(|_| Error::new(&opened.path, 0, "file", Reason::NotASource))?;
        opened.files = opened.image.files(&mut |on_disk, comp| {
            let mut buf = vec![0u8; comp];
            outer_read::read_outer(
                &mut tree_handle,
                &opened.path,
                opened.pfs_offset,
                &opened.image_map,
                on_disk,
                &mut buf,
            )?;
            Ok(buf)
        })?;
        Ok(opened)
    }

    /// The probed source: console, ids, title, version, icon and layout.
    pub fn game(&self) -> Game {
        self.game.clone()
    }

    /// Every inner file, in directory order.
    pub fn files(&self) -> &[InnerFile] {
        &self.files
    }

    /// The inner image's block counters.
    pub fn image_stats(&self) -> BlockStats {
        self.image.stats()
    }

    /// The image's logical size (the NAPS mount size) and its block count.
    pub fn image_extent(&self) -> (u64, usize) {
        (self.image.mount(), self.image.block_count())
    }

    /// Scans every block header and reports compression and entropy types without decoding files.
    pub fn census(&self) -> Result<crate::formats::kraken::census::PackageCensus, Error> {
        pkg5_census::scan(&self.path, self.pfs_offset, &self.image_map, &self.image)
    }

    /// Reads one inner file's bytes by its `/`-separated path.
    pub fn read(&self, inner_path: &str) -> Result<Vec<u8>, Error> {
        let file = self
            .files
            .iter()
            .find(|file| file.path == inner_path)
            .ok_or_else(|| Error::new(&self.path, 0, inner_path, Reason::NotASource))?;
        let mut out = vec![0u8; file.size as usize];
        let mut handle = File::open(Path::new(&self.path))
            .map_err(|_| Error::new(&self.path, 0, "file", Reason::NotASource))?;
        self.image
            .read_at(file.logical, &mut out, &mut |on_disk, comp| {
                let mut buf = vec![0u8; comp];
                outer_read::read_outer(
                    &mut handle,
                    &self.path,
                    self.pfs_offset,
                    &self.image_map,
                    on_disk,
                    &mut buf,
                )?;
                Ok(buf)
            })?;
        Ok(out)
    }

    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    pub(crate) fn read_inner_range(
        &self,
        inner_path: &str,
        offset: u64,
        output: &mut [u8],
        workers: usize,
    ) -> Result<usize, Error> {
        let file = self
            .files
            .iter()
            .find(|file| file.path == inner_path)
            .ok_or_else(|| Error::new(&self.path, 0, inner_path, Reason::NotASource))?;
        let logical = file
            .logical
            .checked_add(offset)
            .ok_or_else(|| Error::new(&self.path, offset, inner_path, Reason::FieldOutOfRange))?;
        pkg5_parallel::read(
            &self.path,
            self.pfs_offset,
            &self.image_map,
            &self.image,
            logical,
            output,
            workers,
        )
    }
}

/// The final open step: reads `naps_pkg_layout.dat` (base is the PFS segment's offset) and
/// resolves the inner image over it. Exactly one CblockInfo placement must cover the mount
/// size exactly.
fn open_inner(
    handle: &mut File,
    name: &str,
    pfs_offset: u64,
    naps_map: &OuterFileMap,
    image_map: &OuterFileMap,
) -> Result<InnerImage, Error> {
    if naps_map.size > naps::MAX_LAYOUT_SIZE {
        return Err(Error::new(
            name,
            naps_map.size,
            "naps_pkg_layout.dat",
            Reason::FieldOutOfRange,
        ));
    }
    let blob = outer_read::read_outer_all(handle, name, pfs_offset, naps_map)?;
    let layout = naps_format::Layout::parse(&blob)?;
    InnerImage::open(name, &layout, image_map.size)
}
