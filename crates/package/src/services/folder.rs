//! Folder probing: gather filesystem facts, recognize the layout, then read only metadata and icon.

use std::path::{Path, PathBuf};

use crate::formats::{folder, overlay::Identity, param_json, sfo};
use crate::model::error::{Error, Reason};
use crate::model::game::{Console, Game, Layout, SourceKind, SourcePath};

const SCE_SYS: &str = "sce_sys";
const PARAM_SFO: &str = "param.sfo";
const PARAM_JSON: &str = "param.json";
const ICON: &str = "icon0.png";
const EBOOT: &str = "eboot.bin";
const MODULE: &str = "sce_module";
const APP0: &str = "app0";
const SOURCE: &str = "source";

/// Probes an extracted folder by required files, never by the folder's name.
pub fn probe(path: &Path) -> Result<Game, Error> {
    let name = path.display().to_string();
    let sys = path.join(SCE_SYS);
    let presence = folder::Presence {
        root_eboot: path.join(EBOOT).is_file(),
        root_module: path.join(MODULE).is_dir(),
        sfo: sys.join(PARAM_SFO).is_file(),
        json: sys.join(PARAM_JSON).is_file(),
        app0: path.join(APP0).is_dir(),
        source_eboot: path.join(SOURCE).join(EBOOT).is_file(),
    };
    let kind = folder::detect(presence)
        .ok_or_else(|| Error::new(&name, 0, "folder layout", Reason::NotASource))?;
    match kind.console {
        Console::Ps4 => probe_sfo(path, &sys, kind.layout),
        Console::Ps5 => probe_json(path, &sys, kind.layout),
    }
}

fn probe_sfo(path: &Path, sys: &Path, layout: Layout) -> Result<Game, Error> {
    let metadata = sys.join(PARAM_SFO);
    let bytes = read(&metadata, "param.sfo")?;
    let parsed = sfo::parse(&metadata.display().to_string(), 0, &bytes)?;
    if parsed.content_id.is_empty() {
        return Err(Error::new(
            metadata.display().to_string(),
            0,
            "CONTENT_ID",
            Reason::NotASource,
        ));
    }
    let icon = read(&sys.join(ICON), "icon0.png")?;
    Ok(game(
        path,
        layout,
        Console::Ps4,
        parsed.title_id,
        parsed.title,
        parsed.app_ver,
        parsed.content_id,
        icon,
    ))
}

fn probe_json(path: &Path, sys: &Path, layout: Layout) -> Result<Game, Error> {
    let metadata = sys.join(PARAM_JSON);
    let bytes = read(&metadata, "param.json")?;
    let parsed = param_json::parse(&metadata.display().to_string(), 0, &bytes)?;
    let icon = read(&sys.join(ICON), "icon0.png")?;
    Ok(game(
        path,
        layout,
        Console::Ps5,
        parsed.title_id,
        parsed.title,
        parsed.version,
        parsed.content_id,
        icon,
    ))
}

#[allow(clippy::too_many_arguments)]
fn game(
    path: &Path,
    layout: Layout,
    console: Console,
    title_id: String,
    title: String,
    version: String,
    content_id: String,
    icon_png: Vec<u8>,
) -> Game {
    Game {
        console,
        title_id,
        title,
        version,
        content_id,
        icon_png,
        source: SourcePath {
            kind: SourceKind::Folder,
            path: path.display().to_string(),
        },
        layout,
    }
}

fn read(path: &PathBuf, field: &str) -> Result<Vec<u8>, Error> {
    std::fs::read(path)
        .map_err(|_| Error::new(path.display().to_string(), 0, field, Reason::NotASource))
}

/// The folder's overlay identity (title id, category, version) from its own `param.sfo` (PS4,
/// which carries CATEGORY) or `param.json` (PS5, which does not — so a PS5 folder has no patch
/// half). `None` when the folder holds neither (not a recognized source). A source's own bytes
/// decide, never its name.
pub fn identity(path: &Path) -> Result<Option<Identity>, Error> {
    let sys = path.join(SCE_SYS);
    let sfo = sys.join(PARAM_SFO);
    if sfo.is_file() {
        let bytes = read(&sfo, "param.sfo")?;
        let parsed = sfo::parse(&sfo.display().to_string(), 0, &bytes)?;
        if parsed.title_id.is_empty() {
            return Ok(None);
        }
        return Ok(Some(Identity {
            title_id: parsed.title_id,
            category: parsed.category,
            version: parsed.app_ver,
        }));
    }
    let json = sys.join(PARAM_JSON);
    if json.is_file() {
        let bytes = read(&json, "param.json")?;
        let parsed = param_json::parse(&json.display().to_string(), 0, &bytes)?;
        return Ok(Some(Identity {
            title_id: parsed.title_id,
            category: String::new(),
            version: parsed.version,
        }));
    }
    Ok(None)
}
