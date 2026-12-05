//! libSceAppContent's temporary data: `sceAppContentTemporaryDataMount2(option, mountPoint)`
//! writes the mount point `/temp0` (a 16-byte name), which the run's storage serves
//! (`/temp0`, mounted with the title's other writable folders); option 1 (FORMAT) empties it
//! first. It mounts once (BUSY after); an option above 1 or no output is PARAMETER.
//! reference-matched: AnyPS5 `libSceAppContent/Export.cpp:22-34,410-425` (the errors, the
//! mount point, FORMAT clearing the folder, BUSY), shadPS4Plus `app_content.cpp:398-408` (the
//! mount point written; no session check, so none here either).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Node, Registry, RegistryError, Store, Value, Vfs};

const LIBRARY: &str = "libSceAppContent";
const PARAMETER: u64 = 0x80d9_0002;
const BUSY: u64 = 0x80d9_0003;
const MOUNT_POINT: &str = "/temp0";
const MOUNT_POINT_BYTES: usize = 16;
const FORMAT: u64 = 1;

pub(super) fn register(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    let mounted = Arc::new(AtomicBool::new(false));
    super::content_space::register(registry, &vfs, Arc::clone(&mounted))?;
    registry.register_with_arity(
        LIBRARY,
        "buYbeLOGWmA",
        "sceAppContentTemporaryDataMount2",
        2,
        Arc::new(move |args| {
            let (option, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            if output == 0 || option > FORMAT {
                return Ok(Value::Integer(PARAMETER));
            }
            if mounted.load(Ordering::SeqCst) {
                return Ok(Value::Integer(BUSY));
            }
            let mut name = [0u8; MOUNT_POINT_BYTES];
            name[..MOUNT_POINT.len()].copy_from_slice(MOUNT_POINT.as_bytes());
            if args.write_memory(output, &name).is_err() {
                return Ok(Value::Integer(PARAMETER));
            }
            if option == FORMAT {
                format(&vfs)?;
            }
            mounted.store(true, Ordering::SeqCst);
            Ok(Value::Integer(0))
        }),
    )
}

/// Removes everything under `/temp0`.
fn format(vfs: &Vfs) -> Result<(), RegistryError> {
    let (mount, root) = vfs.resolve(MOUNT_POINT)?;
    let store = mount.store().ok_or_else(|| {
        RegistryError::new(LIBRARY, MOUNT_POINT, "the temporary data is not writable")
    })?;
    empty(store, &root)
}

fn empty(store: &dyn Store, folder: &str) -> Result<(), RegistryError> {
    let failed = |path: &str, error: String| RegistryError::new(LIBRARY, path.to_owned(), error);
    let entries = store
        .list(folder)
        .map_err(|error| failed(folder, format!("{error:?}")))?;
    for (name, node) in entries {
        let path = match folder {
            "" => name,
            _ => format!("{folder}/{name}"),
        };
        let removed = match node {
            Node::Directory { .. } => {
                empty(store, &path)?;
                store.remove_directory(&path)
            }
            Node::File { .. } => store.remove_file(&path),
        };
        removed.map_err(|error| failed(&path, format!("{error:?}")))?;
    }
    Ok(())
}
