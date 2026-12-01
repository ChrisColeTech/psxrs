//! Changes to a mounted tree by path: `sceKernelMkdir`, `sceKernelRmdir`, `sceKernelUnlink`,
//! `sceKernelRename`. On a mount that takes no writes each is EROFS. Errors are
//! `0x80020000 | errno`: a null path EFAULT; mkdir on an existing path EEXIST; rmdir of a file
//! ENOTDIR, of a directory with entries ENOTEMPTY; unlink of a directory EPERM; a missing path
//! ENOENT; a rename across mounts EXDEV. Listing a directory (`sceKernelGetdirentries`,
//! `sceKernelGetdents`) is not here yet: those imports stay unimplemented by name.
//! reference-matched: shadPS4Plus `kernel/file_system.cpp:528-600, 779-830, 1068-1100` (the
//! checks; the reference removes a directory with its contents and copies on rename, where
//! this follows the kernel's own rules: an occupied directory is refused, a rename moves).
//! `rmdir`, which libc imports, is `sceKernelRmdir` in the POSIX form (-1 and errno).

mod truncate;

use std::sync::Arc;

use crate::mount_store::StoreError;
use crate::startup_file_store::answer;
use crate::startup_files::{NOT_PERMITTED, READ_ONLY, read_path, refuse_unserved_write};
use crate::{Args, Registry, RegistryError, Value, Vfs};

const LIBKERNEL: &str = "libkernel";
const FAULT: u64 = 0x8002_000e;
const CROSS_DEVICE: u64 = 0x8002_0012;

type Change = fn(&dyn crate::mount_store::Store, &str) -> Result<(), StoreError>;

pub(crate) fn register(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    let changes: [(&str, &'static str, Change); 3] = [
        ("1-LFLmRFxxM", "sceKernelMkdir", |store, path| {
            store.create_directory(path)
        }),
        ("naInUjYt3so", "sceKernelRmdir", |store, path| {
            store.remove_directory(path)
        }),
        ("AUXVxWeJU-A", "sceKernelUnlink", |store, path| {
            store.remove_file(path)
        }),
    ];
    for (nid, name, change) in changes {
        let vfs = vfs.clone();
        registry.register_with_arity(
            LIBKERNEL,
            nid,
            name,
            2,
            Arc::new(move |args| {
                let address = args.integer(0).unwrap_or(0);
                if address == 0 {
                    return Ok(Value::Integer(FAULT));
                }
                let guest = read_path(args, address, name)?;
                let (mount, relative) = vfs.resolve(&guest)?;
                let Some(store) = mount.store() else {
                    refuse_unserved_write(name, &guest)?;
                    return Ok(Value::Integer(READ_ONLY));
                };
                match change(store, &relative) {
                    Ok(()) => Ok(Value::Integer(0)),
                    // unlink names a directory: the kernel answers EPERM
                    Err(StoreError::IsDirectory) => Ok(Value::Integer(NOT_PERMITTED)),
                    Err(error) => answer(name, &guest, error),
                }
            }),
        )?;
    }
    if let Some(remove) = registry.function(LIBKERNEL, "naInUjYt3so") {
        let remove = crate::ps5_posix_files::posix_form(remove);
        registry.register_with_arity(LIBKERNEL, "c7ZnT7V1B98", "rmdir", 1, remove)?;
    }
    truncate::register(registry, vfs.clone())?;
    registry.register_with_arity(
        LIBKERNEL,
        "52NcYU9+lEo",
        "sceKernelRename",
        2,
        Arc::new(move |args| rename(args, &vfs)),
    )
}

fn rename(args: &dyn Args, vfs: &Vfs) -> Result<Value, RegistryError> {
    const NAME: &str = "sceKernelRename";
    let (from, to) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if from == 0 || to == 0 {
        return Ok(Value::Integer(FAULT));
    }
    let (from, to) = (read_path(args, from, NAME)?, read_path(args, to, NAME)?);
    let (source, source_path) = vfs.resolve(&from)?;
    let (target, target_path) = vfs.resolve(&to)?;
    let (Some(store), true) = (source.store(), target.store().is_some()) else {
        refuse_unserved_write(NAME, &from)?;
        refuse_unserved_write(NAME, &to)?;
        return Ok(Value::Integer(READ_ONLY));
    };
    // two paths are on one mount when they share its mount point, the first name
    let point = |guest: &str| guest.split('/').nth(1).map(str::to_owned);
    if point(&from) != point(&to) {
        return Ok(Value::Integer(CROSS_DEVICE));
    }
    match store.rename(&source_path, &target_path) {
        Ok(()) => Ok(Value::Integer(0)),
        Err(error) => answer(NAME, &from, error),
    }
}
