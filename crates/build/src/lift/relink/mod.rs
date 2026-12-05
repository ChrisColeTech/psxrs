//! `relink` (docs/03): a finished build takes this program as its host, without its source. The
//! player and the headless runner are copies of this program. The rest of the host is in
//! `lift-image.exe`: the runner and the out-of-line runtime (W-ABI) are generated again and, when
//! the image does not already hold them, compiled and linked with the kept objects. Nothing is
//! translated; a chunk is compiled again only when a header item it uses changed (its key).
//! Everything is checked and made beside the build first, then replaced together.

mod kept;
mod record;
mod replace;
mod staged;

use std::path::{Path, PathBuf};

pub use record::{LinkRecord, native};

use super::model::{LiftError, Manifest, Options};
use super::{cache, hash, progress, publish, runner, runtime, toolchain};
use crate::constants::{play, relink as words, words as common};

pub struct Request<'a> {
    /// What the build is called in a refusal.
    pub name: &'a str,
    pub package: &'a Path,
    /// The player beside the package, for a build with one.
    pub player: Option<&'a Path>,
    /// The program that becomes the host (this one).
    pub host: &'a Path,
}

/// What a relink did besides replacing the host.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct Relinked {
    /// How many kept objects the image was linked from; none when it already held this runner
    /// and this runtime.
    pub linked: Option<usize>,
    /// Of those, how many were compiled again first.
    pub compiled: usize,
    /// Whether the build's `lift-part` DLLs were linked again too.
    pub parts: bool,
}

/// Puts the compilers in the build's job, and relinks.
pub fn relink(request: &Request<'_>, options: Options) -> Result<Relinked, LiftError> {
    cache::confine(options)?;
    run(request, options.jobs)
}

fn run(request: &Request<'_>, jobs: usize) -> Result<Relinked, LiftError> {
    let name = request.name;
    let refuse = |why: LiftError| LiftError(format!("{} {name}: {}", words::CANNOT, why.0));
    let full = |why: LiftError| refuse(LiftError(format!("{}. {}", why.0, words::FULL)));
    let package = std::path::absolute(request.package)?;
    let at = |file: &str| package.join(file);
    let manifest = read_manifest(&at(play::MANIFEST)).map_err(refuse)?;

    let mut used = vec![
        at(words::IMAGE),
        at(words::RUNNER_SOURCE),
        at(words::HEADLESS),
        at(play::MANIFEST),
    ];
    used.extend(request.player.map(Path::to_path_buf));
    let parts = toolchain::kept_parts(&package).map_err(full)?;
    used.extend(parts.iter().map(|part| at(&format!("{part}.dll"))));
    // now, so a running game is named before any work, and again when the files are replaced
    drop(replace::hold(&used).map_err(refuse)?);

    let clang = toolchain::clang().map_err(refuse)?;
    let identity = toolchain::identity(&clang).map_err(refuse)?;
    let old_runner = kept::read(&at(words::RUNNER_SOURCE)).map_err(full)?;
    let values = record::values(&manifest, &String::from_utf8_lossy(&old_runner));
    let unreadable = || full(LiftError(words::RUNNER_UNREADABLE.to_owned()));
    let (entry, addends) = values.ok_or_else(unreadable)?;
    let native = record::native(&manifest, &addends);
    let header = super::generate::package_header().map_err(refuse)?;
    let index = translator::HeaderIndex::new(&header).map_err(LiftError)?;
    let kept = kept::objects(&package, &manifest, &native, &identity, &index).map_err(full)?;
    let source = runner::source(&native, entry).map_err(refuse)?;
    let runtime = runtime::source(native.runtime.guest).map_err(refuse)?;
    let key = record::image_key(&identity, source.as_bytes(), runtime.as_bytes());
    let runtime_key = record::runtime_key(&identity, runtime.as_bytes());
    let whole = kept.iter().all(|(_, object)| object.is_some());
    let same = manifest.link.as_ref().is_some_and(|old| {
        old.image == key && old.protocol == words::PROTOCOL && old_runner == source.as_bytes()
    });
    let image_hash = hash::file(&at(words::IMAGE)).map_err(refuse)?;
    let link = !same || !whole || image_hash != manifest.output_sha256;

    let stage = Stage(publish::staging(&package).map_err(refuse)?);
    let staged = |file: &str| stage.0.join(file);
    let mut moves = Vec::new();
    let mut next = manifest;
    let mut done = Relinked::default();
    if link {
        let old_runtime = next.link.as_ref().map(|old| old.runtime.as_str());
        let made = staged::Made {
            header: &header,
            runner: &source,
            runtime: &runtime,
            runtime_changed: old_runtime != Some(runtime_key.as_str()),
        };
        let tools = staged::Tools {
            clang: &clang,
            identity: &identity,
            index: &index,
            jobs,
        };
        let linked = staged::link(&tools, &package, &stage.0, &parts, kept, &made);
        let (image, files, relinked) = linked.map_err(refuse)?;
        done = relinked;
        next.output_bytes = std::fs::metadata(&image)?.len();
        next.output_sha256 = hash::file(&image)?;
        let output = next.output_sha256.clone();
        next.hashes.insert("output".to_owned(), output);
        next.hashes
            .insert("header".to_owned(), hash::bytes(header.as_bytes()));
        moves.push((image, at(words::IMAGE)));
        moves.extend(files.into_iter().map(|(from, to)| (from, at(&to))));
    }
    progress::report("link", 1, 1);
    copy(request.host, &staged(words::HEADLESS)).map_err(refuse)?;
    let headless = hash::file(&staged(words::HEADLESS))?;
    next.hashes.insert("runner".to_owned(), headless);
    moves.push((staged(words::HEADLESS), at(words::HEADLESS)));
    if let Some(player) = request.player {
        copy(request.host, &staged("player.exe")).map_err(refuse)?;
        moves.push((staged("player.exe"), player.to_path_buf()));
    }
    next.link = Some(LinkRecord {
        protocol: words::PROTOCOL,
        code: words::CODE,
        entry,
        addends,
        image: key,
        runtime: runtime_key,
    });
    publish::write_manifest(&stage.0, &next)?;
    // last: until it is in place, a run refuses an image that the manifest does not name
    moves.push((staged(play::MANIFEST), at(play::MANIFEST)));
    let held = replace::hold(&used).map_err(refuse)?;
    replace::swap(&moves).map_err(refuse)?;
    drop(held);
    Ok(done)
}

/// The folder the new files are made in, removed however the relink ends.
struct Stage(PathBuf);

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) -> Result<(), LiftError> {
    let copied = std::fs::copy(from, to);
    copied
        .map(|_| ())
        .map_err(|error| LiftError(format!("{} to {}: {error}", from.display(), to.display())))
}

fn read_manifest(path: &Path) -> Result<Manifest, LiftError> {
    let failed = |error: serde_json::Error| LiftError(format!("{}: {error}", path.display()));
    let json: serde_json::Value = serde_json::from_slice(&kept::read(path)?).map_err(failed)?;
    if json["backend"] != common::BACKEND_LIFT {
        let native = json["backend"] == "native";
        let why = if native {
            words::NATIVE
        } else {
            "backend is not lift"
        };
        return Err(LiftError(format!("{}: {why}", path.display())));
    }
    serde_json::from_value(json).map_err(failed)
}

#[cfg(test)]
#[path = "../tests/relink.rs"]
mod tests;
