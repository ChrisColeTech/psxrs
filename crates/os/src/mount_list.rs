//! What a directory of a mount holds, and the bytes a title reads it as. A listing is the
//! directory's children by name, sorted (a host folder's own order is not stable), without
//! `.` and `..`.
//! reference-matched: shadPS4Plus `file_sys/directories/normal_directory.cpp:17-60`,
//! `normal_directory.h:30-38` (the record: file number, record length, type 8 for a file and
//! 4 for a directory, name length, the name and its terminator, padded to four bytes; the
//! last record runs to the next 512-byte boundary; only the children are listed). The file
//! number is the entry's place in the listing, from 1 (the reference counts across
//! directories; 0 would mark an unused record).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use crate::mount::Mount;

/// A directory's children: name, and whether it is a directory.
pub type Listing = Vec<(String, bool)>;

const RECORD_HEAD: usize = 8;
const RECORD_ALIGNMENT: usize = 4;
const IMAGE_ALIGNMENT: usize = 0x200;
const TYPE_DIRECTORY: u8 = 4;
const TYPE_FILE: u8 = 8;
/// A name longer than this does not fit a record's length byte.
const NAME_LIMIT: usize = 255;

/// The children of the host folder `root/relative`; None when it is not a directory.
pub(crate) fn host(root: &Path, relative: &str) -> Result<Option<Listing>, String> {
    let path = root.join(relative);
    if !path.is_dir() {
        return Ok(None);
    }
    let mut listing = Listing::new();
    for entry in std::fs::read_dir(&path).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let directory = entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir();
        listing.push((entry.file_name().to_string_lossy().into_owned(), directory));
    }
    listing.sort();
    Ok(Some(listing))
}

/// The children of `relative` among `/`-separated file paths (a package's tree, whose
/// directories are the prefixes of its files); None when no path lies under it.
pub(crate) fn of_paths<'a>(
    paths: impl Iterator<Item = &'a str>,
    relative: &str,
) -> Option<Listing> {
    let mut children = BTreeMap::new();
    for path in paths {
        let below = match relative {
            "" => Some(path),
            folder => path
                .strip_prefix(folder)
                .and_then(|rest| rest.strip_prefix('/')),
        };
        if let Some(below) = below {
            let (name, directory) = match below.split_once('/') {
                Some((name, _)) => (name, true),
                None => (below, false),
            };
            let known: &mut bool = children.entry(name.to_owned()).or_default();
            *known |= directory;
        }
    }
    (!children.is_empty() || relative.is_empty()).then(|| children.into_iter().collect())
}

/// The children every layer has under `relative`, an upper layer's entry hiding a lower
/// one of the same name; None when no layer has the directory.
pub(crate) fn layered(
    layers: &[Arc<dyn Mount>],
    relative: &str,
) -> Result<Option<Listing>, String> {
    let mut children = BTreeMap::new();
    let mut found = false;
    for layer in layers {
        if let Some(listing) = layer.list(relative)? {
            found = true;
            for (name, directory) in listing {
                children.entry(name).or_insert(directory);
            }
        }
    }
    Ok(found.then(|| children.into_iter().collect()))
}

/// The directory as a title reads it: one record per child. A name that does not fit a
/// record is an error naming it.
pub(crate) fn image(listing: &Listing) -> Result<Vec<u8>, String> {
    let mut image = Vec::new();
    let mut last = 0;
    for (index, (name, directory)) in listing.iter().enumerate() {
        if name.len() > NAME_LIMIT {
            return Err(format!("the name {name} is over {NAME_LIMIT} bytes"));
        }
        let length = (RECORD_HEAD + name.len() + 1).next_multiple_of(RECORD_ALIGNMENT);
        last = image.len();
        image.extend_from_slice(&(index as u32 + 1).to_le_bytes());
        image.extend_from_slice(&(length as u16).to_le_bytes());
        image.push(if *directory {
            TYPE_DIRECTORY
        } else {
            TYPE_FILE
        });
        image.push(name.len() as u8);
        image.extend_from_slice(name.as_bytes());
        image.resize(last + length, 0);
    }
    if !image.is_empty() {
        let whole = image.len().next_multiple_of(IMAGE_ALIGNMENT);
        let length = (whole - last) as u16;
        image.resize(whole, 0);
        image[last + 4..last + 6].copy_from_slice(&length.to_le_bytes());
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::{image, of_paths};

    /// A package's directories are the prefixes of its files; a listing's image is records
    /// padded to four bytes, the last one running to the 512-byte boundary.
    #[test]
    fn paths_list_their_children_and_a_listing_is_a_record_image() {
        let paths = ["eboot.bin", "data/a.bin", "data/sub/b.bin", "data2/c"];
        let root = of_paths(paths.iter().copied(), "").expect("root");
        let named = |name: &str, directory: bool| (name.to_owned(), directory);
        let expected = [
            named("data", true),
            named("data2", true),
            named("eboot.bin", false),
        ];
        assert_eq!(root, expected);
        let data = of_paths(paths.iter().copied(), "data").expect("data");
        assert_eq!(data, [named("a.bin", false), named("sub", true)]);
        assert_eq!(
            of_paths(paths.iter().copied(), "dat"),
            None,
            "a prefix of a name"
        );
        assert_eq!(of_paths(std::iter::empty(), ""), Some(Vec::new()));

        let bytes = image(&data).expect("image");
        assert_eq!(bytes.len(), 0x200);
        assert_eq!(
            bytes[..16],
            [
                1, 0, 0, 0, 16, 0, 8, 5, b'a', b'.', b'b', b'i', b'n', 0, 0, 0
            ]
        );
        assert_eq!(bytes[16..20], [2, 0, 0, 0]);
        assert_eq!(
            u16::from_le_bytes([bytes[20], bytes[21]]),
            0x200 - 16,
            "to the boundary"
        );
        assert_eq!(bytes[22..28], [4, 3, b's', b'u', b'b', 0]);
        assert!(image(&Vec::new()).expect("empty").is_empty());
        assert!(image(&vec![("n".repeat(256), false)]).is_err());
    }
}
