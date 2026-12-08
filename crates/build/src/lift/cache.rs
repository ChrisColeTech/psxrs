use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use translator::HeaderIndex;

use super::model::LiftError;
use super::schedule::{self, Limits};
use super::toolchain::{command, failure, flags};
use crate::constants::{compile as budget, words};

pub struct CacheResult {
    pub objects: Vec<PathBuf>,
    pub hits: u64,
    pub misses: u64,
}

/// Puts this process, and so every compiler it starts, in a kill-on-exit job (docs/07 F3).
pub fn confine(options: super::Options) -> Result<(), LiftError> {
    crate::services::platform::confine_children(options.below_normal)
        .map_err(|error| LiftError(format!("{}: {error}", words::CONFINE_FAILED)))
}

/// Compiles every source whose object is not cached: at most `jobs` clang processes at once,
/// admitted by free memory, largest first, stopping at the first failure. `root` holds the
/// header (`index` is its items) and gets the objects.
pub fn compile(
    clang: &Path,
    identity: &str,
    root: &Path,
    sources: Vec<PathBuf>,
    index: &HeaderIndex,
    jobs: usize,
) -> Result<CacheResult, LiftError> {
    let cache = cache_root();
    std::fs::create_dir_all(&cache)?;
    let object_dir = root.join("objects");
    std::fs::create_dir_all(&object_dir)?;
    let total = sources.len();
    let mut objects = Vec::with_capacity(total);
    let mut misses = Vec::new();
    for source in sources {
        let key = key(&source, identity, index)?;
        let task = Task { source, key };
        let object = object_dir.join(format!("{}.o", task.key));
        let cached = cache.join(format!("{}.o", task.key));
        if cached.is_file() {
            std::fs::copy(&cached, &object)?;
            objects.push((task.source, object));
        } else {
            let bytes = std::fs::metadata(&task.source)?.len();
            misses.push((task, bytes));
        }
    }
    let hits = objects.len();
    super::progress::report("compile", hits, total);
    let units = misses;
    let miss_count = units.len();
    let limits = Limits {
        jobs,
        reserve: budget::MEMORY_RESERVE_BYTES,
        retry: Duration::from_millis(budget::ADMISSION_RETRY_MS),
    };
    let probe = || {
        crate::services::platform::available_bytes()
            .map_err(|error| format!("{}: {error}", words::MEMORY_QUERY_FAILED))
    };
    let work = |task: Task| compile_one(clang, root, &cache, &object_dir, task);
    let done =
        |finished: usize, _: usize| super::progress::report("compile", hits + finished, total);
    let compiled = schedule::run(units, limits, &probe, &work, &done).map_err(LiftError)?;
    objects.extend(compiled.into_iter().map(|(_, value)| value));
    objects.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(CacheResult {
        hits: hits as u64,
        misses: miss_count as u64,
        objects: objects.into_iter().map(|value| value.1).collect(),
    })
}

struct Task {
    source: PathBuf,
    key: String,
}

/// The name of a source's object: everything the object depends on (W-ABI): the ABI version,
/// the compiler (`toolchain::identity`, no install path), the flags, the header items the source
/// uses as tokens (`translator::HeaderIndex`: no comment, no space, no unused helper), and the
/// source. An out-of-line helper's body (`psxrs_runtime.c`) and the runner are not in it.
pub fn key(source: &Path, identity: &str, index: &HeaderIndex) -> Result<String, LiftError> {
    let content = std::fs::read(source)?;
    let mut hash = Sha256::new();
    hash.update(b"psxrs-lift-object-v2\0");
    hash.update(translator::ABI_VERSION.to_le_bytes());
    hash.update(identity.as_bytes());
    hash.update(flags(source).join("\0").as_bytes());
    hash.update(b"-I.\0");
    hash.update(index.needed(&content).as_bytes());
    hash.update(b"\0");
    hash.update(content);
    let bytes = hash.finalize();
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn compile_one(
    clang: &Path,
    root: &Path,
    cache: &Path,
    object_dir: &Path,
    task: Task,
) -> Result<(PathBuf, PathBuf), String> {
    let object = object_dir.join(format!("{}.o", task.key));
    let cached = cache.join(format!("{}.o", task.key));
    let failed = |error: std::io::Error| format!("compile {}: {error}", task.source.display());
    let result = command(clang)
        .map_err(|error| error.to_string())?
        .current_dir(root)
        .args(flags(&task.source))
        .arg("-I.")
        .args(["-c", "-o"])
        .arg(&object)
        .arg(&task.source)
        .output()
        .map_err(failed)?;
    if !result.status.success() {
        return Err(format!(
            "compile {} failed: {}",
            task.source.display(),
            failure(&result)
        ));
    }
    let temporary = cache.join(format!("{}.{}.tmp", task.key, std::process::id()));
    std::fs::copy(&object, &temporary).map_err(failed)?;
    if let Err(error) = std::fs::rename(&temporary, &cached)
        && !cached.is_file()
    {
        return Err(failed(error));
    }
    let _ = std::fs::remove_file(temporary);
    Ok((task.source, object))
}

fn cache_root() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe().ok().and_then(|path| {
                path.ancestors()
                    .find(|parent| parent.file_name().is_some_and(|name| name == "target"))
                    .map(Path::to_path_buf)
            })
        })
        .unwrap_or_else(|| PathBuf::from("target"))
        .join("psxrs-lift-cache")
}

#[cfg(test)]
#[path = "tests/cache_keys.rs"]
mod keys;
#[cfg(test)]
#[cfg(windows)]
#[path = "tests/cache.rs"]
mod tests;
