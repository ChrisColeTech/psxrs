//! APR file ids (libkernel): `sceKernelAprResolveFilepaths*` turn guest paths into the ids that
//! APR read commands name, `sceKernelAprGetFileStat` and `sceKernelAprGetFileSize` describe one.
//!
//! The resolve calls take `(prefix?, paths, count, ids?, sizes?, errorIndex? | results?)`. A null
//! path list, a count of 0 or above 1024, or no output at all is EINVAL. The prefix is joined to
//! each path as it is, without a separator, and the two share 1024 bytes with the terminator
//! (ENAMETOOLONG). For each path the id (or `0xffffffff`) and the size (or 0) are written. The
//! plain forms stop at the first failure (its index to `errorIndex`) and return -1 with errno;
//! the `ForEach` forms write each path's result (0 or `0x8002xxxx`) and return how many
//! resolved. Failures of the call itself are -1 with errno.
//! reference-matched: rps5e `ps5hle/filesystem.rs:4234-4400,5100-5130` (the argument order of the
//! eight forms, the checks, the outputs).

mod forms;
mod ids;

use std::sync::Arc;

use crate::startup_time_zone::minus_one;
use crate::{Args, Registry, RegistryError, Value};
use forms::{FORMS, Form};
use ids::INVALID_ID;
pub(super) use ids::Ids;

const LIBKERNEL: &str = "libkernel";
const PATH_ROOM: usize = 1024;
const MOST_PATHS: u64 = 1024;
const INVALID: u64 = 22;
const FAULT: u64 = 14;
const NAME_TOO_LONG: u64 = 63;
const SCE_ERROR: u64 = 0x8002_0000;

/// Registers the APR id calls over the title's files.
pub(super) fn register(registry: &mut Registry, ids: &Ids) -> Result<(), RegistryError> {
    for (nid, name, form) in FORMS {
        let ids = ids.clone();
        let call = Arc::new(move |args: &dyn Args| resolve_form(args, &ids, form));
        registry.register_with_arity(LIBKERNEL, nid, name, form.arity(), call)?;
    }
    let (stat_ids, size_ids) = (ids.clone(), ids.clone());
    registry.register_with_arity(
        LIBKERNEL,
        "ApkYaHb8Sek",
        "sceKernelAprGetFileStat",
        2,
        Arc::new(move |args| stat(args, &stat_ids)),
    )?;
    registry.register_with_arity(
        LIBKERNEL,
        "WvEu7yl3Ivg",
        "sceKernelAprGetFileSize",
        2,
        Arc::new(move |args| size(args, &size_ids)),
    )
}

fn resolve_form(args: &dyn Args, ids: &Ids, form: Form) -> Result<Value, RegistryError> {
    let [prefix, list, count, out_ids, sizes, error_index, results] = form.arguments(args);
    let count = count as u32 as u64;
    if list == 0 || count == 0 || count > MOST_PATHS || (out_ids | sizes | results) == 0 {
        return minus_one(args, INVALID);
    }
    let prefix = match prefix {
        0 => Vec::new(),
        address => match read_string(args, address, PATH_ROOM)? {
            Ok(bytes) => bytes,
            Err(errno) => return minus_one(args, errno),
        },
    };
    let mut resolved = 0u64;
    for index in 0..count {
        let mut pointer = [0u8; 8];
        let path = match args.read_memory(list + index * 8, &mut pointer) {
            Err(_) => Err(FAULT),
            Ok(()) => read_string(args, u64::from_le_bytes(pointer), PATH_ROOM - prefix.len())?,
        };
        let found = match path {
            Err(errno) => Err(errno),
            Ok(path) => {
                let mut full = prefix.clone();
                full.extend_from_slice(&path);
                ids.resolve(&String::from_utf8_lossy(&full))?
            }
        };
        if results != 0 {
            let code = found.err().map_or(0, |errno| SCE_ERROR | errno) as u32;
            args.write_memory(results + index * 4, &code.to_le_bytes())?;
        }
        let (id, size) = found.unwrap_or((INVALID_ID, 0));
        if out_ids != 0 {
            args.write_memory(out_ids + index * 4, &id.to_le_bytes())?;
        }
        if sizes != 0 {
            args.write_memory(sizes + index * 8, &size.to_le_bytes())?;
        }
        match found {
            Ok(_) => resolved += 1,
            Err(errno) if results == 0 => {
                if error_index != 0 {
                    args.write_memory(error_index, &(index as u32).to_le_bytes())?;
                }
                return minus_one(args, errno);
            }
            Err(_) => {}
        }
    }
    Ok(Value::Integer(if results != 0 { resolved } else { 0 }))
}

/// A NUL-terminated string that fits, terminator included, in `room` bytes: EFAULT when it
/// can't be read, ENAMETOOLONG when it doesn't fit.
fn read_string(
    args: &dyn Args,
    address: u64,
    room: usize,
) -> Result<Result<Vec<u8>, u64>, RegistryError> {
    if address == 0 {
        return Ok(Err(FAULT));
    }
    let mut text = Vec::new();
    while text.len() < room {
        let mut byte = [0u8];
        if args
            .read_memory(address + text.len() as u64, &mut byte)
            .is_err()
        {
            return Ok(Err(FAULT));
        }
        if byte[0] == 0 {
            return Ok(Ok(text));
        }
        text.push(byte[0]);
    }
    Ok(Err(NAME_TOO_LONG))
}

/// `(id, SceKernelStat*)`: a file's stat, mode 0777 with its type; a directory reads as empty
/// (size and blocks 0, block size 512). An unknown id is ENOENT, a null output EINVAL.
fn stat(args: &dyn Args, ids: &Ids) -> Result<Value, RegistryError> {
    let (id, output) = (
        args.integer(0).unwrap_or(0) as u32,
        args.integer(1).unwrap_or(0),
    );
    if output == 0 {
        return minus_one(args, INVALID);
    }
    let Some(file) = ids.file(id)? else {
        return minus_one(args, ids::NOT_FOUND);
    };
    let record = match file.directory {
        true => crate::startup_file_io::stat(0o040_777, 0, 0, 512, file.modified),
        false => crate::startup_file_io::file_stat(file.size, file.modified),
    };
    args.write_memory(output, &record)?;
    Ok(Value::Integer(0))
}

/// `(id, uint64_t*)`: the size the resolve found (0 for a directory).
fn size(args: &dyn Args, ids: &Ids) -> Result<Value, RegistryError> {
    let (id, output) = (
        args.integer(0).unwrap_or(0) as u32,
        args.integer(1).unwrap_or(0),
    );
    if output == 0 {
        return minus_one(args, INVALID);
    }
    let Some(file) = ids.file(id)? else {
        return minus_one(args, ids::NOT_FOUND);
    };
    args.write_memory(output, &file.size.to_le_bytes())?;
    Ok(Value::Integer(0))
}
