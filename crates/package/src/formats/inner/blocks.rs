//! Building the inner image's block list from a CblockInfo placement (docs/02 section 2.10):
//! data records advance through the stored bytes, run bases move the write cursor, and
//! mount-kind boundaries inside the image open sparse (zero-filled) regions.

use crate::constants::naps;
use crate::formats::naps::Layout;
use crate::model::error::{Error, Reason};
use crate::model::naps::{BlockStats, Cblock, UBlock};

/// Builds the logical-to-stored block list. The walk must cover the mount size exactly; a
/// placement that ends short or overshoots cannot be the real table.
pub fn walk_blocks(
    file: &str,
    layout: &Layout,
    records: &[Cblock],
    mount: u64,
) -> Result<(Vec<UBlock>, BlockStats), Error> {
    let mut out = Vec::new();
    let mut on_disk = 0u64;
    let mut uncomp = 0u64;
    let mut index = 0usize;
    while index < records.len() {
        let record = records[index];
        if record.is_run_base {
            let Some(next) = records.get(index + 1) else {
                return Err(run_base_error(file, index, Reason::Truncated));
            };
            if next.is_run_base {
                return Err(run_base_error(file, index, Reason::FieldOutOfRange));
            }
            on_disk = record.run_on_disk(next);
            index += 1;
            continue;
        }
        append_sparse(layout, mount, &mut uncomp, &mut out, file)?;
        if uncomp >= mount || index + 1 >= records.len() {
            break;
        }
        let file_end = layout.next_boundary(uncomp, mount);
        let uncomp_len = (naps::UBLOCK_SIZE.min(file_end.saturating_sub(uncomp))) as u32;
        if uncomp_len == 0 {
            break;
        }
        // The next record's offset within its 256 KiB block marks where this block's stored
        // bytes end, for stored and Kraken blocks alike.
        let mut diff = i64::from(records[index + 1].offset_mod) - i64::from(record.offset_mod);
        if diff <= 0 {
            diff += naps::UBLOCK_SIZE as i64;
        }
        let comp = diff as u32;
        out.push(UBlock {
            logical: uncomp,
            on_disk,
            comp,
            uncomp: uncomp_len,
            kraken: record.kraken() || comp != uncomp_len,
            even_comp: record.even_comp(),
            flags: record.kraken_flags(),
        });
        on_disk += u64::from(comp);
        uncomp += u64::from(uncomp_len);
        if uncomp >= mount {
            break;
        }
        index += 1;
    }
    append_sparse(layout, mount, &mut uncomp, &mut out, file)?;
    if uncomp != mount {
        return Err(Error::new(
            file,
            uncomp,
            "block coverage",
            Reason::FieldOutOfRange,
        ));
    }
    let mut stats = BlockStats::default();
    for block in &out {
        if block.comp == 0 {
            stats.sparse += 1;
        } else if block.kraken {
            stats.kraken += 1;
        } else {
            stats.stored += 1;
        }
    }
    Ok((out, stats))
}

fn run_base_error(file: &str, index: usize, reason: Reason) -> Error {
    Error::new(
        file,
        (index * naps::CBLOCK_STRIDE) as u64,
        "run base",
        reason,
    )
}

/// A mount-kind entry below the mount size opens a region with no stored records; it reads as
/// zeros, one 256 KiB block at a time up to the next boundary.
fn append_sparse(
    layout: &Layout,
    mount: u64,
    uncomp: &mut u64,
    out: &mut Vec<UBlock>,
    file: &str,
) -> Result<(), Error> {
    while *uncomp < mount {
        let opens_sparse = match layout.first_at_or_after(*uncomp) {
            Some(entry) => entry.kind == naps::KIND_MOUNT && entry.offset == *uncomp,
            None => false,
        };
        if !opens_sparse {
            return Ok(());
        }
        let end = layout.next_boundary(*uncomp, mount);
        let len = (naps::UBLOCK_SIZE.min(end - *uncomp)) as u32;
        if len == 0 {
            return Err(Error::new(
                file,
                *uncomp,
                "sparse region",
                Reason::FieldOutOfRange,
            ));
        }
        out.push(UBlock {
            logical: *uncomp,
            on_disk: 0,
            comp: 0,
            uncomp: len,
            kraken: false,
            even_comp: 0,
            flags: 0,
        });
        *uncomp += u64::from(len);
    }
    Ok(())
}
