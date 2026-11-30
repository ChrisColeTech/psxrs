//! Reads and queries on the descriptors `startup_files` opens: `sceKernelRead`, `sceKernelPread`
//! (at an offset, the file position kept), `sceKernelLseek` (SET/CUR/END; the POSIX DATA/HOLE
//! extensions are ENOTTY), `sceKernelFstat` and `sceKernelStat`. Stat is the console's 120-byte
//! `struct stat`: a file reports mode 0100777, its size, 512-byte blocks; a directory 040777,
//! size and block size 65536, 128 blocks; `stat` adds the modification time. Reading a directory
//! descriptor fails by name. reference-matched: shadPS4Plus
//! `src/core/libraries/kernel/file_system.cpp:415-524,611-745,885-903`, `file_system.h:22-42`.

use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;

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
                Some(Entry::Directory) => directory_stat(0),
                Some(Entry::File(file)) => file_stat(file_length(file, "sceKernelFstat")?, 0),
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
            let Ok(metadata) = vfs.host_path(&guest)?.metadata() else {
                return Ok(Value::Integer(NOT_FOUND));
            };
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |time| time.as_secs());
            let stat = if metadata.is_dir() {
                directory_stat(modified)
            } else {
                file_stat(metadata.len(), modified)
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
    let file = match files.get_mut(&descriptor) {
        None => return Ok(Value::Integer(BAD_DESCRIPTOR)),
        Some(Entry::Directory) => {
            return Err(RegistryError::new(
                name,
                "descriptor",
                "directory reads are not served",
            ));
        }
        Some(Entry::File(file)) => file,
    };
    let error = |error: std::io::Error| RegistryError::new(name, "file", error.to_string());
    let restore = if positioned {
        let offset = args.integer(3).unwrap_or(0) as i64;
        if offset < 0 {
            return Ok(Value::Integer(INVALID));
        }
        let position = file.stream_position().map_err(error)?;
        file.seek(SeekFrom::Start(offset as u64)).map_err(error)?;
        Some(position)
    } else {
        None
    };
    let mut done = 0u64;
    let mut chunk = [0u8; CHUNK];
    while done < length {
        let want = (length - done).min(CHUNK as u64) as usize;
        let got = file.read(&mut chunk[..want]).map_err(error)?;
        if got == 0 {
            break;
        }
        args.write_memory(buffer + done, &chunk[..got])?;
        done += got as u64;
    }
    if let Some(position) = restore {
        file.seek(SeekFrom::Start(position)).map_err(error)?;
    }
    Ok(Value::Integer(done))
}

fn seek(args: &dyn Args, table: &FileTable) -> Result<Value, RegistryError> {
    const NAME: &str = "sceKernelLseek";
    let descriptor = args.integer(0).unwrap_or(u64::MAX) as u32;
    let offset = args.integer(1).unwrap_or(0) as i64;
    let mut files = table.lock(NAME)?;
    let file = match files.get_mut(&descriptor) {
        None => return Ok(Value::Integer(BAD_DESCRIPTOR)),
        Some(Entry::Directory) => {
            return Err(RegistryError::new(
                NAME,
                "descriptor",
                "directory seeks are not served",
            ));
        }
        Some(Entry::File(file)) => file,
    };
    let error = |error: std::io::Error| RegistryError::new(NAME, "file", error.to_string());
    let base = match args.integer(2).unwrap_or(u64::MAX) as u32 {
        0 => 0,
        1 => file.stream_position().map_err(error)? as i64,
        2 => file_length(file, NAME)? as i64,
        3 | 4 => return Ok(Value::Integer(NO_TTY)),
        _ => return Ok(Value::Integer(INVALID)),
    };
    let Some(target) = base.checked_add(offset).filter(|target| *target >= 0) else {
        return Ok(Value::Integer(INVALID));
    };
    file.seek(SeekFrom::Start(target as u64)).map_err(error)?;
    Ok(Value::Integer(target as u64))
}

fn file_length(file: &std::fs::File, name: &'static str) -> Result<u64, RegistryError> {
    file.metadata()
        .map(|metadata| metadata.len())
        .map_err(|error| RegistryError::new(name, "file", error.to_string()))
}

/// `struct stat`: mode at 8, mtime seconds at 40, size at 72, blocks at 80, block size at 88.
fn stat(mode: u16, size: u64, blocks: u64, block_size: u32, modified: u64) -> [u8; STAT_SIZE] {
    let mut out = [0u8; STAT_SIZE];
    out[8..10].copy_from_slice(&mode.to_le_bytes());
    out[40..48].copy_from_slice(&modified.to_le_bytes());
    out[72..80].copy_from_slice(&size.to_le_bytes());
    out[80..88].copy_from_slice(&blocks.to_le_bytes());
    out[88..92].copy_from_slice(&block_size.to_le_bytes());
    out
}

fn file_stat(size: u64, modified: u64) -> [u8; STAT_SIZE] {
    stat(0o100_777, size, size.div_ceil(512), 512, modified)
}

fn directory_stat(modified: u64) -> [u8; STAT_SIZE] {
    stat(0o040_777, 65_536, 128, 65_536, modified)
}
