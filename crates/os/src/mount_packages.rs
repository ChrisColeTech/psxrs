//! A PS4 package served in place as a mount: files are read by position, a 64 KiB block at a
//! time. The metadata a title reads under `sce_sys` (`param.sfo`, `playgo-chunk.dat`,
//! `icon0.png`, `trophy/trophyNN.trp`) lives in the package's entry table and is served from
//! there, whole (an encrypted entry is refused by name). Directories are the
//! prefixes of the file paths. A file's time is the package's, as the host reports it. A patch
//! over its application is two of these in a `LayeredMount`.

use std::path::Path;
use std::sync::Arc;

use package::constants::cnt_ids::{
    ENTRY_ID_ICON0, ENTRY_ID_PARAM_SFO, ENTRY_ID_PLAYGO_CHUNK_DAT, ENTRY_ID_TROPHY_FIRST,
    TROPHY_ENTRIES,
};
use package::services::{Pkg4, Pkg4Reader};

use crate::mount::{FileSource, Mount, Node, epoch_seconds};

const METADATA_FOLDER: &str = "sce_sys";
const TROPHY_PREFIX: &str = "sce_sys/trophy/trophy";
const TROPHY_SUFFIX: &str = ".trp";
const METADATA: [(&str, u32); 3] = [
    ("sce_sys/param.sfo", ENTRY_ID_PARAM_SFO),
    ("sce_sys/playgo-chunk.dat", ENTRY_ID_PLAYGO_CHUNK_DAT),
    ("sce_sys/icon0.png", ENTRY_ID_ICON0),
];

pub struct PackageMount {
    package: Arc<Pkg4>,
    modified: u64,
}

impl std::fmt::Debug for PackageMount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackageMount")
            .field("package", &self.package.path())
            .finish()
    }
}

impl PackageMount {
    /// Opens and fully validates the package.
    pub fn open(path: &Path) -> Result<Self, package::Error> {
        Ok(Self {
            package: Arc::new(Pkg4::open(path)?),
            modified: epoch_seconds(path.metadata().and_then(|data| data.modified())),
        })
    }

    /// The bytes of the metadata entry served at `relative`.
    fn metadata(&self, relative: &str) -> Result<Option<Vec<u8>>, String> {
        let Some(id) = metadata_id(relative) else {
            return Ok(None);
        };
        self.package.metadata(id).map_err(|e| e.to_string())
    }
}

/// The entry id served at `relative`: a fixed metadata file, or `sce_sys/trophy/trophyNN.trp`.
fn metadata_id(relative: &str) -> Option<u32> {
    if let Some((_, id)) = METADATA.iter().find(|(path, _)| *path == relative) {
        return Some(*id);
    }
    let number = relative
        .strip_prefix(TROPHY_PREFIX)?
        .strip_suffix(TROPHY_SUFFIX)?;
    if number.len() != 2 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number: u32 = number.parse().ok()?;
    (number < TROPHY_ENTRIES).then_some(ENTRY_ID_TROPHY_FIRST + number)
}

impl Mount for PackageMount {
    fn node(&self, relative: &str) -> Result<Option<Node>, String> {
        let modified = self.modified;
        let files = self.package.files();
        if let Some(file) = files.iter().find(|file| file.path == relative) {
            let size = file.size.max(0) as u64;
            return Ok(Some(Node::File { size, modified }));
        }
        if let Some(bytes) = self.metadata(relative)? {
            let size = bytes.len() as u64;
            return Ok(Some(Node::File { size, modified }));
        }
        let folder = format!("{relative}/");
        let directory = relative.is_empty()
            || relative == METADATA_FOLDER
            || files.iter().any(|file| file.path.starts_with(&folder));
        Ok(directory.then_some(Node::Directory { modified }))
    }

    fn open(&self, relative: &str) -> Result<Option<Box<dyn FileSource>>, String> {
        let reader = Pkg4Reader::open(&self.package, relative).map_err(|e| e.to_string())?;
        if let Some(reader) = reader {
            return Ok(Some(Box::new(reader)));
        }
        Ok(self
            .metadata(relative)?
            .map(|bytes| Box::new(bytes) as Box<dyn FileSource>))
    }

    /// The inner tree's children, and under `sce_sys` the metadata entries served there.
    fn list(&self, relative: &str) -> Result<Option<crate::mount_list::Listing>, String> {
        let files = self.package.files();
        let mut paths: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
        if relative.is_empty() || relative.starts_with(METADATA_FOLDER) {
            let fixed = METADATA.iter().map(|(path, _)| (*path).to_owned());
            let trophies = (0..TROPHY_ENTRIES)
                .map(|number| format!("{TROPHY_PREFIX}{number:02}{TROPHY_SUFFIX}"));
            for path in fixed.chain(trophies) {
                if self.metadata(&path)?.is_some() {
                    paths.push(path);
                }
            }
        }
        let paths = paths.iter().map(String::as_str);
        Ok(crate::mount_list::of_paths(paths, relative))
    }
}

impl FileSource for Pkg4Reader {
    fn size(&self) -> Result<u64, String> {
        Ok(Pkg4Reader::size(self))
    }

    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize, String> {
        Pkg4Reader::read_at(self, offset, out).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::metadata_id;

    /// Metadata paths name their entry ids; anything else is the inner tree's.
    #[test]
    fn metadata_paths_name_their_entry_ids() {
        assert_eq!(metadata_id("sce_sys/param.sfo"), Some(0x1000));
        assert_eq!(metadata_id("sce_sys/playgo-chunk.dat"), Some(0x1001));
        assert_eq!(metadata_id("sce_sys/trophy/trophy00.trp"), Some(0x1400));
        assert_eq!(metadata_id("sce_sys/trophy/trophy99.trp"), Some(0x1463));
        for other in [
            "sce_sys/trophy/trophy100.trp",
            "sce_sys/trophy/trophy0.trp",
            "sce_sys/trophy/trophy+1.trp",
            "sce_sys/trophy/trophy00.trp.bak",
            "sce_sys/keystone",
            "eboot.bin",
        ] {
            assert_eq!(metadata_id(other), None, "{other}");
        }
    }
}
