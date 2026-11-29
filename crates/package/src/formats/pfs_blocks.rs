//! Outer-PFS block lists (docs/02 section 2.10): an inode's 12 direct slots, then indirect
//! levels (triple at most). Indirect block bytes reach the walk through a closure, so this
//! layer stays pure.

use crate::constants::pfs;
use crate::formats::pfs_outer::InodeLayout;
use crate::model::error::{Error, Reason};
use crate::model::pfs_outer::{OuterInode, Superblock};

/// Walks an inode's block list: `count` block numbers from the direct slots, then indirect
/// levels. `read_block` returns one block's raw bytes (the service reads it positionally).
pub fn block_list(
    file: &str,
    superblock: &Superblock,
    layout: &InodeLayout,
    inode: &OuterInode,
    count: u64,
    read_block: &mut dyn FnMut(u64) -> Result<Vec<u8>, Error>,
) -> Result<Vec<u64>, Error> {
    let mut out = Vec::new();
    let direct = count.min(pfs::DIRECT_BLOCKS as u64) as usize;
    out.extend_from_slice(&inode.direct[..direct]);
    let per_block = superblock.pointers_per_block(layout.stride);
    let mut level = 0;
    while (out.len() as u64) < count {
        if level >= 3 {
            return Err(Error::new(
                file,
                0,
                "block list",
                Reason::Unsupported("outer files deeper than triple-indirect blocks"),
            ));
        }
        walk_indirect(
            file,
            superblock,
            layout,
            inode.indirect[level],
            level,
            count,
            per_block,
            &mut out,
            read_block,
        )?;
        level += 1;
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn walk_indirect(
    file: &str,
    superblock: &Superblock,
    layout: &InodeLayout,
    block: u64,
    depth: usize,
    count: u64,
    per_block: usize,
    out: &mut Vec<u64>,
    read_block: &mut dyn FnMut(u64) -> Result<Vec<u8>, Error>,
) -> Result<(), Error> {
    let buf = read_block(block)?;
    if buf.len() != superblock.block_size as usize {
        return Err(Error::new(file, block, "indirect block", Reason::Truncated));
    }
    for index in 0..per_block {
        if out.len() as u64 >= count {
            break;
        }
        let ptr = layout.pointer(&buf, 0, index, file, block)?;
        if depth == 0 {
            out.push(ptr);
        } else {
            walk_indirect(
                file,
                superblock,
                layout,
                ptr,
                depth - 1,
                count,
                per_block,
                out,
                read_block,
            )?;
        }
    }
    Ok(())
}
