//! libSceAppContent's free-space queries, `(mountPoint *, u64 *availableSpaceKb)`, answered in
//! KiB (bytes / 1024) from the host volume behind the mount (`Store::free_bytes`):
//! - `TemporaryDataGetAvailableSpaceKb`: `/temp0`, once `TemporaryDataMount2` has mounted it;
//!   the volume's free space.
//! - `DownloadDataGetAvailableSpaceKb`: `/download0`, the title's quota (`downloadDataSize` in
//!   `param.json`, `DOWNLOAD_DATA_SIZE` in `param.sfo`, MiB) less what its files use (each
//!   rounded up to a KiB), and never more than the volume has; a title with no quota gets 0.
//!
//! A null argument or an unreadable mount point is PARAMETER, any other mount point
//! NOT_MOUNTED. Like `TemporaryDataMount2` here, neither checks the session (shadPS4Plus does
//! not; AnyPS5 answers NOT_INITIALIZED before `sceAppContentInitialize`, which GTA VI calls
//! first). psxrs mounts no `/download1`/`/download2` (no `Download0Expand` either), so those
//! are NOT_MOUNTED.
//! reference-matched: AnyPS5 `libSceAppContent/Export.cpp:302-332` (download: the quota in
//! KiB, the used size, the minimum with the host's space, 0 without a quota), `:382-407`
//! (temporary: mounted and `/temp0`, the host's available bytes / 1024), `:22-25` (the codes);
//! rps5e `ps5hle/app_content.rs:196-226` (the same checks and KiB output).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Args, Mount, Node, Registry, RegistryError, Store, Value, Vfs};

const LIBRARY: &str = "libSceAppContent";
const TEMPORARY: &str = "sceAppContentTemporaryDataGetAvailableSpaceKb";
const DOWNLOAD: &str = "sceAppContentDownloadDataGetAvailableSpaceKb";
const PARAMETER: u64 = 0x80d9_0002;
const NOT_MOUNTED: u64 = 0x80d9_0004;
const MOUNT_POINT_BYTES: usize = 16;
const KIB: u64 = 1024;
const QUOTA_KEYS: [&str; 2] = ["DOWNLOAD_DATA_SIZE", "downloadDataSize"];

/// Registers both queries; `mounted` is `/temp0`'s state, set by `TemporaryDataMount2`.
pub(super) fn register(
    registry: &mut Registry,
    vfs: &Vfs,
    mounted: Arc<AtomicBool>,
) -> Result<(), RegistryError> {
    let temporary = vfs.clone();
    registry.register_with_arity(
        LIBRARY,
        "SaKib2Ug0yI",
        TEMPORARY,
        2,
        Arc::new(move |args| {
            let Some(output) = checked(args, "/temp0")? else {
                return Ok(Value::Integer(PARAMETER));
            };
            if output == 0 || !mounted.load(Ordering::SeqCst) {
                return Ok(Value::Integer(NOT_MOUNTED));
            }
            let (mount, _) = temporary.resolve("/temp0")?;
            let free = free_kib(mount.as_ref(), TEMPORARY)?;
            answer(args, output, free)
        }),
    )?;
    let vfs = vfs.clone();
    registry.register_with_arity(
        LIBRARY,
        "Gl6w5i0JokY",
        DOWNLOAD,
        2,
        Arc::new(move |args| {
            let Some(output) = checked(args, "/download0")? else {
                return Ok(Value::Integer(PARAMETER));
            };
            if output == 0 {
                return Ok(Value::Integer(NOT_MOUNTED));
            }
            let quota = u64::from(crate::startup_app_param::title_integer(
                &vfs, DOWNLOAD, QUOTA_KEYS,
            )?) * KIB;
            if quota == 0 {
                return answer(args, output, 0);
            }
            let (mount, root) = vfs.resolve("/download0")?;
            let used = used_kib(mount.as_ref(), &root)?;
            let free = free_kib(mount.as_ref(), DOWNLOAD)?;
            answer(args, output, quota.saturating_sub(used).min(free))
        }),
    )
}

/// The output address when both arguments are present and the mount point readable (0 when
/// it names another mount point); none for the parameter error.
fn checked(args: &dyn Args, point: &str) -> Result<Option<u64>, RegistryError> {
    let (mount, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if mount == 0 || output == 0 {
        return Ok(None);
    }
    let mut name = [0u8; MOUNT_POINT_BYTES];
    if args.read_memory(mount, &mut name).is_err() {
        return Ok(None);
    }
    let end = name
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(name.len());
    Ok(Some(if &name[..end] == point.as_bytes() {
        output
    } else {
        0
    }))
}

/// The store of a mount that takes writes; another kind is a configuration error.
fn writable<'a>(mount: &'a dyn Mount, name: &'static str) -> Result<&'a dyn Store, RegistryError> {
    mount
        .store()
        .ok_or_else(|| RegistryError::new(name, "mount", "the mount is not writable"))
}

fn free_kib(mount: &dyn Mount, name: &'static str) -> Result<u64, RegistryError> {
    let bytes = writable(mount, name)?
        .free_bytes()
        .map_err(|error| RegistryError::new(name, "host volume", format!("{error:?}")))?;
    Ok(bytes / KIB)
}

/// The KiB the files under `folder` take, each rounded up to a whole KiB.
fn used_kib(mount: &dyn Mount, folder: &str) -> Result<u64, RegistryError> {
    let store = writable(mount, DOWNLOAD)?;
    let entries = store
        .list(folder)
        .map_err(|error| RegistryError::new(DOWNLOAD, folder.to_owned(), format!("{error:?}")))?;
    let mut used = 0u64;
    for (name, node) in entries {
        let path = match folder {
            "" => name,
            _ => format!("{folder}/{name}"),
        };
        used = used.saturating_add(match node {
            Node::Directory { .. } => used_kib(mount, &path)?,
            Node::File { size, .. } => size.div_ceil(KIB),
        });
    }
    Ok(used)
}

fn answer(args: &dyn Args, output: u64, kib: u64) -> Result<Value, RegistryError> {
    if args.write_memory(output, &kib.to_le_bytes()).is_err() {
        return Ok(Value::Integer(PARAMETER));
    }
    Ok(Value::Integer(0))
}
