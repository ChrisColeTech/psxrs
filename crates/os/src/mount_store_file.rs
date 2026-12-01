//! A host file open for reading and writing: what a writable mount hands the file calls.

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};

use crate::mount::FileSource;
use crate::mount_store::FileStore;

pub(crate) struct HostFile {
    file: File,
    /// Every write lands at the end (`O_APPEND`).
    append: bool,
}

impl HostFile {
    pub fn new(file: File, append: bool) -> Self {
        Self { file, append }
    }
}

impl FileSource for HostFile {
    fn size(&self) -> Result<u64, String> {
        self.file.size()
    }

    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize, String> {
        self.file.read_at(offset, out)
    }

    fn store(&mut self) -> Option<&mut dyn FileStore> {
        Some(self)
    }
}

impl FileStore for HostFile {
    fn write_at(&mut self, offset: u64, bytes: &[u8]) -> Result<u64, String> {
        let from = if self.append {
            SeekFrom::End(0)
        } else {
            SeekFrom::Start(offset)
        };
        let start = self.file.seek(from).map_err(|error| error.to_string())?;
        self.file
            .write_all(bytes)
            .map_err(|error| error.to_string())?;
        Ok(start + bytes.len() as u64)
    }

    fn set_len(&mut self, length: u64) -> Result<(), String> {
        self.file.set_len(length).map_err(|error| error.to_string())
    }

    fn sync(&mut self) -> Result<(), String> {
        self.file.sync_all().map_err(|error| error.to_string())
    }
}
