//! Checked range routing from an inner file to the package block scheduler.

use crate::model::VfsReadProfile;
use crate::model::error::{Error, Reason};
use crate::services::{Pkg5, pkg5_parallel};

impl Pkg5 {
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
        Ok(self
            .read_inner_range_profiled(inner_path, offset, output, workers)?
            .workers)
    }

    pub(crate) fn read_inner_range_profiled(
        &self,
        inner_path: &str,
        offset: u64,
        output: &mut [u8],
        workers: usize,
    ) -> Result<VfsReadProfile, Error> {
        let file = self
            .files
            .iter()
            .find(|file| file.path == inner_path)
            .ok_or_else(|| Error::new(&self.path, 0, inner_path, Reason::NotASource))?;
        let logical = file
            .logical
            .checked_add(offset)
            .ok_or_else(|| Error::new(&self.path, offset, inner_path, Reason::FieldOutOfRange))?;
        pkg5_parallel::read_profiled(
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
