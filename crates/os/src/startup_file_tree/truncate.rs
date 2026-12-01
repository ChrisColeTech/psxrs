//! `sceKernelTruncate(path, length)`: cuts a file to `length` bytes or extends it with zeros. A
//! negative length is EINVAL, a null path EFAULT, a missing file ENOENT and a directory EISDIR.
//! reference-matched: rps5e `ps5hle/filesystem.rs:2930-2945` (the length before the path, the
//! file opened for writing and resized). A mount that takes no writes is EROFS, as for this
//! family's other changes (rps5e: EACCES).

use std::sync::Arc;

use super::{FAULT, LIBKERNEL};
use crate::startup_file_store::answer;
use crate::startup_files::{
    INVALID, IS_DIRECTORY, NOT_FOUND, READ_ONLY, read_path, refuse_unserved_write,
};
use crate::{Args, Node, OpenMode, Registry, RegistryError, Value, Vfs};

const NAME: &str = "sceKernelTruncate";

pub(super) fn register(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBKERNEL,
        "WlyEA-sLDf0",
        NAME,
        2,
        Arc::new(move |args| truncate(args, &vfs)),
    )
}

fn truncate(args: &dyn Args, vfs: &Vfs) -> Result<Value, RegistryError> {
    let (address, length) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if (length as i64) < 0 {
        return Ok(Value::Integer(INVALID));
    }
    if address == 0 {
        return Ok(Value::Integer(FAULT));
    }
    let guest = read_path(args, address, NAME)?;
    let (mount, relative) = vfs.resolve(&guest)?;
    let Some(store) = mount.store() else {
        refuse_unserved_write(NAME, &guest)?;
        return Ok(Value::Integer(READ_ONLY));
    };
    match vfs.node(&guest)? {
        None => return Ok(Value::Integer(NOT_FOUND)),
        Some(Node::Directory { .. }) => return Ok(Value::Integer(IS_DIRECTORY)),
        Some(_) => {}
    }
    let mode = OpenMode {
        write: true,
        create: false,
        exclusive: false,
        truncate: false,
        append: false,
    };
    let mut file = match store.open(&relative, mode) {
        Ok(file) => file,
        Err(error) => return answer(NAME, &guest, error),
    };
    let writer = file
        .store()
        .ok_or_else(|| RegistryError::new(NAME, &guest, "opened for writing, not writable"))?;
    writer
        .set_len(length)
        .map_err(|reason| RegistryError::new(NAME, &guest, reason))?;
    Ok(Value::Integer(0))
}
