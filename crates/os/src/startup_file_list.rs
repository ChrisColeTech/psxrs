//! Reading a directory: `sceKernelGetdirentries` and `sceKernelGetdents`. An open directory
//! is read like a file of records (`mount_list.rs` builds them when the first read asks):
//! each call copies the next bytes of that image and moves the descriptor's position.
//! reference-matched: shadPS4Plus `kernel/file_system.cpp:931-1005` (an unknown descriptor
//! EBADF, then a buffer under 512 bytes EINVAL, then a descriptor that is no directory
//! EINVAL; the position before the read written to `basep`; the bytes read returned, 0 at
//! the end), `file_sys/directories/normal_directory.cpp:61-75, 133-139` (the read is a plain
//! copy from the image).

use std::sync::Arc;

use crate::mount::Mount;
use crate::startup_files::{BAD_DESCRIPTOR, Entry, FileTable, INVALID};
use crate::{Args, Registry, RegistryError, Value};

const SMALLEST_BUFFER: u64 = 512;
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
    let image = cursor.image(name)?;
    let end = image.len().min(position.saturating_add(length as usize));
    let part = image.get(position..end).unwrap_or_default().to_vec();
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
