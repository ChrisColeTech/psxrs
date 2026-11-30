//! The guest's file descriptors over the VFS: `sceKernelOpen` and `sceKernelClose`. `/app0` is the
//! title's read-only package root: opening a file there for writing, creating or truncating is
//! EROFS; a missing file is ENOENT; a directory opens (O_DIRECTORY or not) only for reading. Errors
//! are `0x80020000 | errno`. Descriptors start at 3 (0-2 are the standard streams) and the lowest
//! free one is reused. Device paths (`/dev/...`) and writes to other mounts fail by name.
//! reference-matched: shadPS4Plus `src/core/libraries/kernel/file_system.cpp:75-248,251-284`
//! (flag checks and their order), `file_system.h:53-66` (flag values), `kernel.cpp:93-95`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::mount::{FileSource, Node};
use crate::{Args, Registry, RegistryError, Value, Vfs};

pub(crate) const BAD_DESCRIPTOR: u64 = 0x8002_0009;
pub(crate) const INVALID: u64 = 0x8002_0016;
pub(crate) const NOT_FOUND: u64 = 0x8002_0002;
const NOT_PERMITTED: u64 = 0x8002_0001;
const EXISTS: u64 = 0x8002_0011;
const NOT_DIRECTORY: u64 = 0x8002_0014;
const IS_DIRECTORY: u64 = 0x8002_0015;
const READ_ONLY: u64 = 0x8002_001e;
const ACCESS: u64 = 0x3;
const CREATE: u64 = 0x200;
const TRUNCATE: u64 = 0x400;
const EXCLUSIVE: u64 = 0x800;
const DIRECTORY: u64 = 0x2_0000;
const FIRST_DESCRIPTOR: u32 = 3;
const PATH_LIMIT: usize = 1024;
const PATH_STEP: usize = 64;

/// An open descriptor: a file read by position (a host file or a package's inner file) with the
/// descriptor's own offset, or a directory.
pub(crate) enum Entry {
    File {
        source: Box<dyn FileSource>,
        position: u64,
    },
    Directory,
}

#[derive(Clone, Default)]
pub(crate) struct FileTable(Arc<Mutex<BTreeMap<u32, Entry>>>);

impl FileTable {
    pub(crate) fn lock(
        &self,
        name: &'static str,
    ) -> Result<MutexGuard<'_, BTreeMap<u32, Entry>>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new(name, "file table", "lock poisoned"))
    }
}

/// Registers the file calls over `vfs`.
pub fn register_files(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    let table = FileTable::default();
    let open_table = table.clone();
    let open_vfs = vfs.clone();
    registry.register(
        "libkernel",
        "1G3lF1Gg1k8",
        "sceKernelOpen",
        Arc::new(move |args| open(args, &open_vfs, &open_table)),
    )?;
    let close_table = table.clone();
    registry.register(
        "libkernel",
        "UK2Tl2DWUns",
        "sceKernelClose",
        Arc::new(move |args| {
            let descriptor = args.integer(0).unwrap_or(u64::MAX) as u32;
            if descriptor < FIRST_DESCRIPTOR {
                return Ok(Value::Integer(NOT_PERMITTED));
            }
            let closed = close_table.lock("sceKernelClose")?.remove(&descriptor);
            Ok(Value::Integer(if closed.is_some() {
                0
            } else {
                BAD_DESCRIPTOR
            }))
        }),
    )?;
    crate::startup_file_io::register(registry, table, vfs)
}

/// The NUL-terminated guest string at `address`, at most `PATH_LIMIT` bytes.
pub(crate) fn read_path(
    args: &dyn Args,
    address: u64,
    name: &'static str,
) -> Result<String, RegistryError> {
    let mut path = Vec::new();
    while path.len() < PATH_LIMIT {
        let mut chunk = [0u8; PATH_STEP];
        args.read_memory(address + path.len() as u64, &mut chunk)?;
        if let Some(end) = chunk.iter().position(|byte| *byte == 0) {
            path.extend_from_slice(&chunk[..end]);
            return String::from_utf8(path)
                .map_err(|error| RegistryError::new(name, "path", error.to_string()));
        }
        path.extend_from_slice(&chunk);
    }
    Err(RegistryError::new(
        name,
        "path",
        "no terminator within 1024 bytes",
    ))
}

fn open(args: &dyn Args, vfs: &Vfs, table: &FileTable) -> Result<Value, RegistryError> {
    const NAME: &str = "sceKernelOpen";
    let (address, flags) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if address == 0 || flags & ACCESS == ACCESS {
        return Ok(Value::Integer(INVALID));
    }
    let guest = read_path(args, address, NAME)?;
    if guest.starts_with("/dev/") {
        return Err(RegistryError::new(
            NAME,
            guest,
            "device files are not served",
        ));
    }
    // Write access or truncation; creating an existing entry is neither.
    let writing = flags & ACCESS != 0 || flags & TRUNCATE != 0;
    if (writing || flags & CREATE != 0) && !guest.starts_with("/app0/") {
        return Err(RegistryError::new(
            NAME,
            guest,
            "writable mounts are not served",
        ));
    }
    let node = vfs.node(&guest)?;
    if flags & CREATE != 0 && node.is_some() && flags & EXCLUSIVE != 0 {
        return Ok(Value::Integer(EXISTS));
    }
    let Some(node) = node else {
        return Ok(Value::Integer(if flags & CREATE != 0 {
            READ_ONLY
        } else {
            NOT_FOUND
        }));
    };
    let directory = matches!(node, Node::Directory { .. });
    let entry = if directory || flags & DIRECTORY != 0 {
        if !directory {
            return Ok(Value::Integer(NOT_DIRECTORY));
        }
        if writing {
            return Ok(Value::Integer(IS_DIRECTORY));
        }
        Entry::Directory
    } else if writing {
        return Ok(Value::Integer(READ_ONLY));
    } else {
        let source = vfs
            .open(&guest)?
            .ok_or_else(|| RegistryError::new(NAME, guest, "the file went away"))?;
        Entry::File {
            source,
            position: 0,
        }
    };
    let mut files = table.lock(NAME)?;
    let descriptor = (FIRST_DESCRIPTOR..)
        .find(|candidate| !files.contains_key(candidate))
        .unwrap_or(FIRST_DESCRIPTOR);
    files.insert(descriptor, entry);
    Ok(Value::Integer(u64::from(descriptor)))
}
