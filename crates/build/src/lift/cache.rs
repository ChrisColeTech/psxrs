use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

use super::model::LiftError;
use super::toolchain::FLAGS;

pub struct CacheResult {
    pub objects: Vec<PathBuf>,
    pub hits: u64,
    pub misses: u64,
}

pub fn compile(
    clang: &Path,
    identity: &str,
    root: &Path,
    sources: Vec<PathBuf>,
    header: &[u8],
) -> Result<CacheResult, LiftError> {
    let cache = cache_root();
    std::fs::create_dir_all(&cache)?;
    let object_dir = root.join("objects");
    std::fs::create_dir_all(&object_dir)?;
    let tasks = sources
        .into_iter()
        .map(|source| task(source, identity, header))
        .collect::<Result<Vec<_>, _>>()?;
    let queue = Arc::new(Mutex::new(VecDeque::from(tasks)));
    let results = Arc::new(Mutex::new(Vec::new()));
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let queue = Arc::clone(&queue);
            let results = Arc::clone(&results);
            let cache = &cache;
            let object_dir = &object_dir;
            scope.spawn(move || {
                loop {
                    let task = queue.lock().ok().and_then(|mut values| values.pop_front());
                    let Some(task) = task else { break };
                    let result = compile_one(clang, root, cache, object_dir, task);
                    if let Ok(mut values) = results.lock() {
                        values.push(result);
                    }
                }
            });
        }
    });
    let mut values = Arc::try_unwrap(results)
        .map_err(|_| LiftError("object result workers are still active".to_owned()))?
        .into_inner()
        .map_err(|_| LiftError("object result lock is poisoned".to_owned()))?;
    let mut compiled = Vec::with_capacity(values.len());
    for value in values.drain(..) {
        compiled.push(value?);
    }
    compiled.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(CacheResult {
        hits: compiled.iter().filter(|value| value.2).count() as u64,
        misses: compiled.iter().filter(|value| !value.2).count() as u64,
        objects: compiled.into_iter().map(|value| value.1).collect(),
    })
}

struct Task {
    source: PathBuf,
    key: String,
}

fn task(source: PathBuf, identity: &str, header: &[u8]) -> Result<Task, LiftError> {
    let content = std::fs::read(&source)?;
    let mut hash = Sha256::new();
    hash.update(b"psxrs-lift-object-v1\0");
    hash.update(identity.as_bytes());
    hash.update(FLAGS.join("\0").as_bytes());
    hash.update(b"-I.");
    hash.update(header);
    hash.update(content);
    let key = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(Task { source, key })
}

fn compile_one(
    clang: &Path,
    root: &Path,
    cache: &Path,
    object_dir: &Path,
    task: Task,
) -> Result<(PathBuf, PathBuf, bool), LiftError> {
    let cached = cache.join(format!("{}.o", task.key));
    let object = object_dir.join(format!("{}.o", task.key));
    if cached.is_file() {
        std::fs::copy(&cached, &object)?;
        return Ok((task.source, object, true));
    }
    let result = Command::new(clang)
        .current_dir(root)
        .args(FLAGS)
        .arg("-I.")
        .args(["-c", "-o"])
        .arg(&object)
        .arg(&task.source)
        .output()?;
    if !result.status.success() {
        return Err(LiftError(format!(
            "compile {} failed: {}",
            task.source.display(),
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }
    let temporary = cache.join(format!("{}.{}.tmp", task.key, std::process::id()));
    std::fs::copy(&object, &temporary)?;
    if let Err(error) = std::fs::rename(&temporary, &cached)
        && !cached.is_file()
    {
        return Err(error.into());
    }
    let _ = std::fs::remove_file(temporary);
    Ok((task.source, object, false))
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
