//! A PS4 package served in place as a mount: files are read by position, a 64 KiB block at a
//! time. The metadata a title reads under `sce_sys` (`param.sfo`, `playgo-chunk.dat`,
//! `icon0.png`) lives in the package's entry table and is served from there. Directories are the
//! prefixes of the file paths. A file's time is the package's, as the host reports it. A patch
//! over its application is two of these in a `LayeredMount`.

use std::path::Path;
use std::sync::Arc;

use package::constants::cnt_ids::{ENTRY_ID_ICON0, ENTRY_ID_PARAM_SFO, ENTRY_ID_PLAYGO_CHUNK_DAT};
use package::services::{Pkg4, Pkg4Reader};

use crate::mount::{FileSource, Mount, Node, epoch_seconds};

const METADATA_FOLDER: &str = "sce_sys";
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
        let Some((_, id)) = METADATA.iter().find(|(path, _)| *path == relative) else {
            return Ok(None);
        };
        self.package.metadata(*id).map_err(|e| e.to_string())
    }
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
}

impl FileSource for Pkg4Reader {
    fn size(&self) -> Result<u64, String> {
        Ok(Pkg4Reader::size(self))
    }

    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize, String> {
        Pkg4Reader::read_at(self, offset, out).map_err(|error| error.to_string())
    }
}
