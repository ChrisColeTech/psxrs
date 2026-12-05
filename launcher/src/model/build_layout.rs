//! Where a game's build goes: `<source folder>\psxrs\<name>`, or `<Build location>\psxrs\<name>`
//! when Settings > Build location is set.

use super::path_text::{from_native, join, parent};
use crate::constants::engine as e;

fn trimmed(path: &str) -> String {
    let mut p = from_native(path);
    while p.len() > 1 && p.ends_with('/') && !p.ends_with(":/") {
        p.pop();
    }
    p
}

/// The build folder of a new entry: `<base>/psxrs/<output name>`, base = the Build location, else
/// the source's folder (a package's folder, or the folder that holds the game folder).
pub fn build_dir_for(source: &str, output_root: &str, output_name: &str) -> String {
    let base = if output_root.trim().is_empty() {
        parent(&trimmed(source))
    } else {
        trimmed(output_root)
    };
    join(&join(&base, e::BUILDS_FOLDER), output_name)
}
