//! Read-in-place VFS over a PS5 package: normalized list/stat and checked range/file reads. The
//! package remains positional and read-only; concurrent calls use independent file handles.

use std::path::Path;

use crate::constants::kraken;
use crate::model::error::{Error, Reason};
use crate::model::{VfsReadProfile, VfsStat};
use crate::services::Pkg5;

pub struct Pkg5Vfs {
    package: Pkg5,
    workers: usize,
}

impl Pkg5Vfs {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        Self::open_with_workers(path, workers)
    }

    pub fn open_with_workers(path: &Path, workers: usize) -> Result<Self, Error> {
        Ok(Self {
            package: Pkg5::open(path)?,
            workers: workers.clamp(1, kraken::MAX_WORKERS),
        })
    }

    pub fn worker_count(&self) -> usize {
        self.workers
    }

    pub fn list(&self) -> Vec<VfsStat> {
        self.package
            .files()
            .iter()
            .map(|file| VfsStat {
                path: file.path.clone(),
                size: file.size,
            })
            .collect()
    }

    pub fn stat(&self, path: &str) -> Option<VfsStat> {
        self.package
            .files()
            .iter()
            .find(|file| file.path == path)
            .map(|file| VfsStat {
                path: file.path.clone(),
                size: file.size,
            })
    }

    pub fn read_range(&self, path: &str, offset: u64, len: usize) -> Result<Vec<u8>, Error> {
        let mut output = self.range_buffer(path, offset, len)?;
        if !output.is_empty() {
            self.package
                .read_inner_range(path, offset, &mut output, self.workers)?;
        }
        Ok(output)
    }

    pub fn read_range_profiled(
        &self,
        path: &str,
        offset: u64,
        len: usize,
    ) -> Result<(Vec<u8>, VfsReadProfile), Error> {
        let mut output = self.range_buffer(path, offset, len)?;
        let profile = if !output.is_empty() {
            self.package
                .read_inner_range_profiled(path, offset, &mut output, self.workers)?
        } else {
            VfsReadProfile::default()
        };
        Ok((output, profile))
    }

    fn range_buffer(&self, path: &str, offset: u64, len: usize) -> Result<Vec<u8>, Error> {
        let stat = self
            .stat(path)
            .ok_or_else(|| Error::new(self.package.path(), 0, path, Reason::NotASource))?;
        offset
            .checked_add(len as u64)
            .filter(|end| *end <= stat.size)
            .ok_or_else(|| {
                Error::new(
                    self.package.path(),
                    offset,
                    format!("VFS range {path}"),
                    Reason::FieldOutOfRange,
                )
            })?;
        Ok(vec![0u8; len])
    }

    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, Error> {
        self.read_file_profiled(path).map(|(bytes, _)| bytes)
    }

    pub fn read_file_profiled(&self, path: &str) -> Result<(Vec<u8>, VfsReadProfile), Error> {
        let stat = self
            .stat(path)
            .ok_or_else(|| Error::new(self.package.path(), 0, path, Reason::NotASource))?;
        let len = usize::try_from(stat.size).map_err(|_| {
            Error::new(
                self.package.path(),
                stat.size,
                path,
                Reason::FieldOutOfRange,
            )
        })?;
        self.read_range_profiled(path, 0, len)
    }
}
