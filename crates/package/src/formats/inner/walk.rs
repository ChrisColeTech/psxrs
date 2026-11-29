//! The inner image's directory walk (docs/02 section 2.10): depth-first from uroot over the
//! flat inode table, loop-checked, names checked as plain path components, files recorded with
//! their logical addresses and sizes.

use crate::constants::pfs;
use crate::formats::cnt_embedded::has_plain_components;
use crate::formats::dir_records;
use crate::model::error::{Error, Reason};
use crate::model::inner::{InnerFile, InnerTree};

/// Fetches logical bytes of the image when a directory does not sit in the decoded tail.
pub(crate) type ReadAt<'a> = dyn FnMut(u64, &mut [u8]) -> Result<(), Error> + 'a;

/// Depth-first walk from uroot into the files under it. `read_at` fetches logical bytes when a
/// directory does not sit inside the already-decoded tail.
pub(crate) fn walk_dirs(
    file: &str,
    inner_tree: &InnerTree,
    tail: &[u8],
    mount: u64,
    read_at: &mut ReadAt<'_>,
) -> Result<Vec<InnerFile>, Error> {
    let mut files = Vec::new();
    let mut seen = vec![false; inner_tree.inodes.len()];
    walk_dir(
        file, inner_tree, tail, mount, 0, "", false, &mut files, &mut seen, read_at,
    )?;
    if files.is_empty() {
        return Err(Error::new(
            file,
            inner_tree.tail_base,
            "uroot",
            Reason::NotASource,
        ));
    }
    Ok(files)
}

#[allow(clippy::too_many_arguments)]
fn walk_dir(
    file: &str,
    inner_tree: &InnerTree,
    tail: &[u8],
    mount: u64,
    ino: u32,
    path: &str,
    under_uroot: bool,
    files: &mut Vec<InnerFile>,
    seen: &mut [bool],
    read_at: &mut ReadAt<'_>,
) -> Result<(), Error> {
    let dir = *inner_tree
        .inodes
        .get(ino as usize)
        .ok_or_else(|| Error::new(file, 0, "inner inode", Reason::FieldOutOfRange))?;
    if seen[ino as usize] {
        return Ok(());
    }
    seen[ino as usize] = true;
    if !dir.is_dir() || dir.size == 0 || dir.size > pfs::MAX_OUTER_DIR_SIZE {
        return Err(Error::new(
            file,
            dir.logical,
            "inner directory",
            Reason::FieldOutOfRange,
        ));
    }
    let local_start = dir
        .logical
        .checked_sub(inner_tree.tail_base)
        .map(|start| start as usize);
    let bytes = match local_start
        .and_then(|start| tail.get(start..start.checked_add(dir.size as usize)?))
    {
        Some(slice) => slice.to_vec(),
        None => {
            let mut buf = vec![0u8; dir.size as usize];
            read_at(dir.logical, &mut buf)?;
            buf
        }
    };
    let records = dir_records::read_dir(file, dir.logical, &bytes, inner_tree.block_size as usize)?;
    for record in records {
        if record.name == b"." || record.name == b".." {
            continue;
        }
        let name = String::from_utf8(record.name.clone())
            .map_err(|_| Error::new(file, dir.logical, "inner file name", Reason::UnsafePath))?;
        if !has_plain_components(&name) || name.contains(['/', '\\', ':']) {
            return Err(Error::new(
                file,
                dir.logical,
                "inner file name",
                Reason::UnsafePath,
            ));
        }
        let is_uroot = path.is_empty() && name == "uroot";
        let child_path = if is_uroot {
            String::new()
        } else if path.is_empty() {
            name
        } else {
            format!("{path}/{name}")
        };
        match record.kind {
            pfs::DIRENT_KIND_DIR => walk_dir(
                file,
                inner_tree,
                tail,
                mount,
                record.ino,
                &child_path,
                under_uroot || is_uroot,
                files,
                seen,
                read_at,
            )?,
            kind if kind == pfs::DIRENT_KIND_FILE && under_uroot => {
                let child = inner_tree.inodes.get(record.ino as usize).ok_or_else(|| {
                    Error::new(file, dir.logical, "dirent inode", Reason::FieldOutOfRange)
                })?;
                if child.logical.saturating_add(child.size) > mount {
                    return Err(Error::new(
                        file,
                        child.logical,
                        "inner file extent",
                        Reason::FieldOutOfRange,
                    ));
                }
                files.push(InnerFile {
                    path: child_path,
                    logical: child.logical,
                    size: child.size,
                });
            }
            _ => {}
        }
    }
    Ok(())
}
