//! What a relink makes beside the build (W-ABI): the runner, the header and the runtime as this
//! program generates them, the objects of any chunk whose key changed, the image, and the
//! `lift-part` DLLs when the runtime or their objects changed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use translator::HeaderIndex;

use super::Relinked;
use crate::constants::{compile, relink as words};
use crate::lift::model::LiftError;
use crate::lift::{cache, progress, runtime, toolchain};

/// The texts this program generates for the build.
pub struct Made<'a> {
    pub header: &'a str,
    pub runner: &'a str,
    pub runtime: &'a str,
    /// The runtime differs from the one the build's parts were linked with.
    pub runtime_changed: bool,
}

pub struct Tools<'a> {
    pub clang: &'a Path,
    pub identity: &'a str,
    pub index: &'a HeaderIndex,
    pub jobs: usize,
}

/// A file made in the stage, and its name in the package.
pub type StagedFile = (PathBuf, String);

/// Writes the texts in `stage`, compiles the kept sources that have no object for this key,
/// and links. Gives the image, the other files that go into the package, and what was done.
pub fn link(
    tools: &Tools<'_>,
    package: &Path,
    stage: &Path,
    parts: &[String],
    kept: Vec<(PathBuf, Option<PathBuf>)>,
    made: &Made<'_>,
) -> Result<(PathBuf, Vec<StagedFile>, Relinked), LiftError> {
    let write = |name: &str, text: &str| {
        let path = stage.join(name);
        std::fs::write(&path, text)
            .map_err(|error| LiftError(format!("{}: {error}", path.display())))
    };
    write(words::RUNNER_SOURCE, made.runner)?;
    write(words::HEADER, made.header)?;
    write(runtime::SOURCE, made.runtime)?;
    let functions = package.join(compile::FUNCTIONS_HEADER);
    std::fs::copy(&functions, stage.join(compile::FUNCTIONS_HEADER))
        .map_err(|error| LiftError(format!("{}: {error}", functions.display())))?;
    let missing: Vec<PathBuf> = kept
        .iter()
        .filter(|(_, object)| object.is_none())
        .map(|(source, _)| source.clone())
        .collect();
    let compiled = match missing.is_empty() {
        true => Vec::new(),
        false => {
            let (clang, identity) = (tools.clang, tools.identity);
            let sources = missing.clone();
            cache::compile(clang, identity, stage, sources, tools.index, tools.jobs)?.objects
        }
    };
    if compiled.len() != missing.len() {
        return Err(LiftError(format!(
            "{} objects compiled for {} sources",
            compiled.len(),
            missing.len()
        )));
    }
    let fresh: HashMap<&PathBuf, &PathBuf> = missing.iter().zip(&compiled).collect();
    let mut objects = Vec::with_capacity(kept.len());
    for (source, object) in &kept {
        let fresh = fresh.get(source).map(|object| (*object).clone());
        objects.extend(object.clone().or(fresh));
    }
    let parts_too = !parts.is_empty() && (made.runtime_changed || !missing.is_empty());
    progress::report("link", 0, 1);
    let clang = tools.clang;
    let image = toolchain::relink(clang, package, stage, parts, &objects, parts_too)?;
    // the header and the runtime are replaced only when their text changed
    let differs =
        |name: &str, text: &str| std::fs::read(package.join(name)).ok() != Some(text.into());
    let texts = [
        (words::RUNNER_SOURCE, made.runner),
        (words::HEADER, made.header),
        (runtime::SOURCE, made.runtime),
    ];
    let mut files: Vec<StagedFile> = texts
        .iter()
        .filter(|(name, text)| *name == words::RUNNER_SOURCE || differs(name, text))
        .map(|(name, _)| (stage.join(name), (*name).to_owned()))
        .collect();
    for object in compiled {
        let name = object
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        files.extend(name.map(|name| (object.clone(), format!("objects/{name}"))));
    }
    for part in parts.iter().filter(|_| parts_too) {
        for file in [format!("{part}.dll"), format!("{part}.rsp")] {
            files.push((stage.join(&file), file));
        }
    }
    let done = Relinked {
        linked: Some(objects.len()),
        compiled: missing.len(),
        parts: parts_too,
    };
    Ok((image, files, done))
}
