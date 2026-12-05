//! Reads and queries on the descriptors `startup_files` opens: `sceKernelRead`, `sceKernelPread`
//! (at an offset, the file position kept), `sceKernelLseek` (SET/CUR/END; the POSIX DATA/HOLE
//! extensions are ENOTTY), `sceKernelFstat` and `sceKernelStat`. Stat is the console's 120-byte
//! `struct stat`: a file reports mode 0100777, its size, 512-byte blocks; a directory 040777,
//! size and block size 65536, 128 blocks; `stat` adds the modification time. Reading a directory
//! descriptor fails by name. reference-matched: shadPS4Plus
//! `src/core/libraries/kernel/file_system.cpp:415-524,611-745,885-903`, `file_system.h:22-42`.

use std::sync::Arc;

use crate::mount::{FileSource, Node};
use crate::startup_files::{BAD_DESCRIPTOR, Entry, FileTable, INVALID, NOT_FOUND, read_path};
use crate::{Args, Registry, RegistryError, Value, Vfs};

const FAULT: u64 = 0x8002_000e;
const NO_TTY: u64 = 0x8002_0019;
const CHUNK: usize = 4096;
const STAT_SIZE: usize = 120;

pub(crate) fn register(
    registry: &mut Registry,
    table: FileTable,
    vfs: Vfs,
) -> Result<(), RegistryError> {
    for (nid, name, positioned) in [
        ("Cg4srZ6TKbU", "sceKernelRead", false),
        ("+r3rMFwItV4", "sceKernelPread", true),
    ] {
        let table = table.clone();
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| read(args, &table, positioned, name)),
        )?;
    }
    let seek_table = table.clone();
    registry.register(
        "libkernel",
        "oib76F-12fk",
        "sceKernelLseek",
        Arc::new(move |args| seek(args, &seek_table)),
    )?;
    registry.register(
        "libkernel",
        "kBwCPsYX-m4",
        "sceKernelFstat",
        Arc::new(move |args| {
            let output = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(FAULT));
            }
            let files = table.lock("sceKernelFstat")?;
            let stat = match files.get(&(args.integer(0).unwrap_or(u64::MAX) as u32)) {
                None => return Ok(Value::Integer(BAD_DESCRIPTOR)),
                Some(Entry::Directory(_)) => directory_stat(0),
                Some(Entry::File { source, .. }) => {
                    file_stat(file_length(source.as_ref(), "sceKernelFstat")?, 0)
                }
            };
            args.write_memory(output, &stat)?;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        "libkernel",
        "eV9wAD2riIA",
        "sceKernelStat",
        Arc::new(move |args| {
            let (path, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            if path == 0 || output == 0 {
                return Ok(Value::Integer(FAULT));
            }
            let guest = read_path(args, path, "sceKernelStat")?;
            let stat = match vfs.node(&guest)? {
                None => return Ok(Value::Integer(NOT_FOUND)),
                Some(Node::Directory { modified }) => directory_stat(modified),
                Some(Node::File { size, modified }) => file_stat(size, modified),
            };
            args.write_memory(output, &stat)?;
            Ok(Value::Integer(0))
        }),
    )
}

fn read(
    args: &dyn Args,
    table: &FileTable,
    positioned: bool,
    name: &'static str,
) -> Result<Value, RegistryError> {
    let descriptor = args.integer(0).unwrap_or(u64::MAX) as u32;
    let (buffer, length) = (args.integer(1).unwrap_or(0), args.integer(2).unwrap_or(0));
    let mut files = table.lock(name)?;
    let (source, position) = match files.get_mut(&descriptor) {
        None => return Ok(Value::Integer(BAD_DESCRIPTOR)),
        Some(Entry::Directory(_)) => {
            return Err(RegistryError::new(
                name,
                "descriptor",
                "directory reads are not served",
            ));
        }
        Some(Entry::File { source, position }) => (source, position),
    };
    // A positioned read starts at its own offset and leaves the descriptor's where it was.
    let start = if positioned {
        let offset = args.integer(3).unwrap_or(0) as i64;
        if offset < 0 {
            return Ok(Value::Integer(INVALID));
        }
        offset as u64
    } else {
        *position
    };
    let mut done = 0u64;
    let mut chunk = vec![0u8; CHUNK];
    while done < length {
        let want = (length - done).min(CHUNK as u64) as usize;
        let got = source
            .read_at(start + done, &mut chunk[..want])
            .map_err(|error| RegistryError::new(name, "file", error))?;
        if got == 0 {
            break;
        }
        args.write_memory(buffer + done, &chunk[..got])?;
        done += got as u64;
    }
    if !positioned {
        *position = start + done;
    }
    Ok(Value::Integer(done))
}

fn seek(args: &dyn Args, table: &FileTable) -> Result<Value, RegistryError> {
    const NAME: &str = "sceKernelLseek";
    let descriptor = args.integer(0).unwrap_or(u64::MAX) as u32;
    let offset = args.integer(1).unwrap_or(0) as i64;
    let mut files = table.lock(NAME)?;
    let (source, position) = match files.get_mut(&descriptor) {
        None => return Ok(Value::Integer(BAD_DESCRIPTOR)),
        Some(Entry::Directory(_)) => {
            return Err(RegistryError::new(
                NAME,
                "descriptor",
                "directory seeks are not served",
            ));
        }
        Some(Entry::File { source, position }) => (source, position),
    };
    let base = match args.integer(2).unwrap_or(u64::MAX) as u32 {
        0 => 0,
        1 => *position as i64,
        2 => file_length(source.as_ref(), NAME)? as i64,
        3 | 4 => return Ok(Value::Integer(NO_TTY)),
        _ => return Ok(Value::Integer(INVALID)),
    };
    let Some(target) = base.checked_add(offset).filter(|target| *target >= 0) else {
        return Ok(Value::Integer(INVALID));
    };
    *position = target as u64;
    Ok(Value::Integer(target as u64))
}

fn file_length(file: &dyn FileSource, name: &'static str) -> Result<u64, RegistryError> {
    file.size()
        .map_err(|error| RegistryError::new(name, "file", error))
}

/// `struct stat`: mode at 8, mtime seconds at 40, size at 72, blocks at 80, block size at 88.
pub(crate) fn stat(
    mode: u16,
    size: u64,
    blocks: u64,
    block_size: u32,
    modified: u64,
) -> [u8; STAT_SIZE] {
    let mut out = [0u8; STAT_SIZE];
    out[8..10].copy_from_slice(&mode.to_le_bytes());
    out[40..48].copy_from_slice(&modified.to_le_bytes());
    out[72..80].copy_from_slice(&size.to_le_bytes());
    out[80..88].copy_from_slice(&blocks.to_le_bytes());
    out[88..92].copy_from_slice(&block_size.to_le_bytes());
    out
}

pub(crate) fn file_stat(size: u64, modified: u64) -> [u8; STAT_SIZE] {
    stat(0o100_777, size, size.div_ceil(512), 512, modified)
}

fn directory_stat(modified: u64) -> [u8; STAT_SIZE] {
    stat(0o040_777, 65_536, 128, 65_536, modified)
}
