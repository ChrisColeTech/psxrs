//! Reading a directory: `sceKernelGetdirentries` and `sceKernelGetdents`. An open directory
//! is read like a file of records (`mount_list.rs` builds them when the first read asks):
//! each call copies the next whole 512-byte blocks of that image that fit, and moves the
//! descriptor's position past them. A block holds whole records, so a read does too.
//! reference-matched: shadPS4Plus `kernel/file_system.cpp:931-1005` (an unknown descriptor
//! EBADF, then a buffer under 512 bytes EINVAL, then a descriptor that is no directory
//! EINVAL; the position before the read written to `basep`; the bytes read returned, 0 at
//! the end), `file_sys/directories/normal_directory.cpp:61-75, 133-139` (the read is a copy
//! from the image), and rps5e `ps5hle/filesystem.rs:2526-2550` (a buffer that is not a
//! multiple of 512 is used up to one, which shadPS4Plus does not do).

use std::sync::Arc;

use crate::mount::Mount;
use crate::mount_list::BLOCK;
use crate::startup_files::{BAD_DESCRIPTOR, Entry, FileTable, INVALID};
use crate::{Args, Registry, RegistryError, Value};

const SMALLEST_BUFFER: u64 = BLOCK as u64;
/// The step of a copy into guest memory (a backend's memory request has a size limit).
const STEP: usize = 4096;

/// Where an open directory's reads stand.
#[derive(Default)]
pub(crate) struct Cursor {
    mount: Option<Arc<dyn Mount>>,
    relative: String,
    /// The directory's records, as they were at the first read.
    image: Option<Vec<u8>>,
    position: usize,
}

impl Cursor {
    pub(crate) fn new(mount: Arc<dyn Mount>, relative: &str) -> Self {
        Self {
            mount: Some(mount),
            relative: relative.to_owned(),
            ..Self::default()
        }
    }

    fn image(&mut self, name: &'static str) -> Result<&[u8], RegistryError> {
        if self.image.is_none() {
            let failed = |detail: String| RegistryError::new(name, &self.relative, detail);
            let mount = self
                .mount
                .as_ref()
                .ok_or_else(|| failed("the directory has no mount".to_owned()))?;
            let listing = mount
                .list(&self.relative)
                .map_err(failed)?
                .ok_or_else(|| failed("the directory went away".to_owned()))?;
            self.image = Some(crate::mount_list::image(&listing).map_err(failed)?);
        }
        Ok(self.image.as_deref().unwrap_or_default())
    }
}

/// What a read into `length` bytes gets from `position`: whole blocks, as many as fit; nothing
/// only at the end.
fn blocks(image: &[u8], position: usize, length: u64) -> &[u8] {
    let room = length as usize / BLOCK * BLOCK;
    let end = image.len().min(position.saturating_add(room));
    image.get(position..end).unwrap_or_default()
}

fn read(
    args: &dyn Args,
    table: &FileTable,
    name: &'static str,
    based: bool,
) -> Result<Value, RegistryError> {
    let argument = |index: usize| args.integer(index).unwrap_or(0);
    let (buffer, length) = (argument(1), argument(2));
    let base = if based { argument(3) } else { 0 };
    let mut files = table.lock(name)?;
    let cursor = match files.get_mut(&(argument(0) as u32)) {
        None => return Ok(Value::Integer(BAD_DESCRIPTOR)),
        Some(_) if length < SMALLEST_BUFFER => return Ok(Value::Integer(INVALID)),
        Some(Entry::File { .. }) => return Ok(Value::Integer(INVALID)),
        Some(Entry::Directory(cursor)) => cursor,
    };
    let position = cursor.position;
    let part = blocks(cursor.image(name)?, position, length).to_vec();
    if base != 0 {
        args.write_memory(base, &(position as u64).to_le_bytes())?;
    }
    for (index, step) in part.chunks(STEP).enumerate() {
        args.write_memory(buffer + (index * STEP) as u64, step)?;
    }
    cursor.position = position + part.len();
    Ok(Value::Integer(part.len() as u64))
}

pub(crate) fn register(registry: &mut Registry, table: FileTable) -> Result<(), RegistryError> {
    let calls = [
        ("taRWhTJFTgE", "sceKernelGetdirentries", true),
        ("j2AIqSqJP0w", "sceKernelGetdents", false),
    ];
    for (nid, name, based) in calls {
        let table = table.clone();
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| read(args, &table, name, based)),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BLOCK, blocks};

    /// Any position a read returned can be read from again, and gives what it gave before; the
    /// end, a position past it and the largest length give nothing more.
    #[test]
    fn reads_are_whole_blocks_from_any_returned_position() {
        let image: Vec<u8> = (0..BLOCK * 5).map(|at| (at / 7) as u8).collect();
        for (length, each) in [(512, 1), (513, 1), (1023, 1), (1024, 2), (1600, 3)] {
            let (mut position, mut returned) = (0, vec![0]);
            while position < image.len() {
                let part = blocks(&image, position, length);
                let expected = (each * BLOCK).min(image.len() - position);
                assert_eq!(part.len(), expected, "{length} bytes at {position}");
                position += part.len();
                returned.push(position);
            }
            assert!(blocks(&image, position, length).is_empty(), "the end");
            for pair in returned.windows(2) {
                let again = blocks(&image, pair[0], length);
                assert_eq!(again, &image[pair[0]..pair[1]]);
            }
        }
        assert_eq!(blocks(&image, BLOCK, u64::MAX), &image[BLOCK..]);
        assert!(blocks(&image, image.len() + BLOCK, 4096).is_empty());
        assert!(blocks(&[], 0, 4096).is_empty());
    }
}
