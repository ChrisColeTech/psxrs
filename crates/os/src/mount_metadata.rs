//! A dump's own `sce_sys`, below its `app0` folder. A dump tool's layout (`app0`, `source`,
//! `sce_sys` side by side) keeps the package's metadata beside the application's tree, and
//! some of it only there: GTA VI's `app0/sce_sys/trophy2` is empty while the dump's
//! `sce_sys/trophy2` holds `trophy00.ucp`, which libSceNpTrophy2 reads as
//! `/app0/sce_sys/trophy2/trophy00.ucp` (rps5e, AnyPS5). Layered under the `app0` folder, this
//! mount serves the dump's `sce_sys` files `app0` lacks, and nothing outside `sce_sys`.

use crate::mount::{FileSource, HostMount, Mount, Node};

const METADATA: &str = "sce_sys";

#[derive(Clone, Debug)]
pub struct MetadataMount {
    dump: HostMount,
}

impl MetadataMount {
    /// The dump folder that holds `sce_sys`.
    pub fn new(dump: std::path::PathBuf) -> Self {
        Self {
            dump: HostMount::new(dump),
        }
    }
}

/// Whether `relative` lies in `sce_sys` (or is it).
fn inside(relative: &str) -> bool {
    relative == METADATA || relative.starts_with("sce_sys/")
}

impl Mount for MetadataMount {
    fn node(&self, relative: &str) -> Result<Option<Node>, String> {
        if inside(relative) {
            self.dump.node(relative)
        } else {
            Ok(None)
        }
    }

    fn open(&self, relative: &str) -> Result<Option<Box<dyn FileSource>>, String> {
        if inside(relative) {
            self.dump.open(relative)
        } else {
            Ok(None)
        }
    }

    fn list(&self, relative: &str) -> Result<Option<crate::mount_list::Listing>, String> {
        if inside(relative) {
            self.dump.list(relative)
        } else {
            Ok(None)
        }
    }
}
