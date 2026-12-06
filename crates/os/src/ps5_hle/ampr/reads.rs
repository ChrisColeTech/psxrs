//! APR reads: up to `size` bytes of file `id` from `offset` into guest memory, 4 MiB at a time.
//! A short file gives a short read and the rest of the destination reads as zeros; an unknown id
//! is ENOENT and a destination that can't be written EFAULT. The files stay open (at most 512,
//! then all are closed) so that a stream of reads doesn't open its file each time.
//! reference-matched: rps5e `ps5hle/ampr/engine.rs:380-470` (short reads, the zeroed rest, the
//! errors, the bounded set of open files).

use std::collections::HashMap;

use super::super::apr::Ids;
use super::worker::FAULT;
use crate::{FileSource, GuestAccess};

const CHUNK: u64 = 4 << 20;
const MOST_OPEN: usize = 512;
const NOT_FOUND: u64 = 0x8002_0002;

pub(in crate::ps5_hle) struct Reader {
    ids: Ids,
    open: HashMap<u32, Box<dyn FileSource>>,
}

impl Reader {
    pub(in crate::ps5_hle) fn new(ids: Ids) -> Self {
        Self {
            ids,
            open: HashMap::new(),
        }
    }

    /// 0, or the command's error.
    pub(super) fn read(
        &mut self,
        memory: &dyn GuestAccess,
        id: u32,
        (destination, size): (u64, u64),
        offset: u64,
    ) -> u64 {
        let start = std::time::Instant::now();
        if !self.open.contains_key(&id) {
            if self.open.len() >= MOST_OPEN {
                self.open.clear();
            }
            match self.ids.open(id) {
                Ok(Some(file)) => {
                    self.open.insert(id, file);
                }
                _ => return NOT_FOUND,
            }
        }
        let Some(file) = self.open.get_mut(&id) else {
            return NOT_FOUND;
        };
        let mut buffer = vec![0u8; CHUNK.min(size) as usize];
        let mut done = 0u64;
        let mut ended = false;
        let mut in_file = std::time::Duration::ZERO;
        while done < size {
            let want = (buffer.len() as u64).min(size - done) as usize;
            let chunk = &mut buffer[..want];
            let reading = std::time::Instant::now();
            let got = match ended {
                true => 0,
                false => file.read_at(offset + done, chunk).unwrap_or(0),
            };
            in_file += reading.elapsed();
            // Past the end of the file (or a failed read) the destination reads as zeros.
            if got < want {
                ended = true;
                chunk[got..].fill(0);
            }
            if memory.write(destination + done, chunk).is_err() {
                return FAULT;
            }
            done += want as u64;
        }
        super::read_order::placed(id, offset, size);
        super::usage::read((id, offset, size), start.elapsed(), in_file);
        0
    }
}
