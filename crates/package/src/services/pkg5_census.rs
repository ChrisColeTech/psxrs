//! Read-only census of every resolved inner-image block and entropy array in a PS5 package.

use std::fs::File;
use std::path::Path;

use crate::formats::inner::InnerImage;
use crate::formats::kraken::census::{PackageCensus, inspect_block};
use crate::formats::kraken::census_files;
use crate::model::error::{Error, Reason};
use crate::model::inner::InnerFile;
use crate::model::pfs_outer::OuterFileMap;
use crate::services::outer_read;

pub(crate) fn scan(
    path: &str,
    pfs_offset: u64,
    image_map: &OuterFileMap,
    image: &InnerImage,
    files: &[InnerFile],
) -> Result<PackageCensus, Error> {
    let mut handle = File::open(Path::new(path))
        .map_err(|_| Error::new(path, 0, "census package", Reason::NotASource))?;
    let mut result = PackageCensus::default();
    let mut blocks = Vec::new();
    let mut found = Vec::new();
    for block in image.blocks() {
        if block.comp == 0 {
            result.sparse_blocks += 1;
            continue;
        }
        if !block.kraken && block.comp == block.uncomp {
            result.stored_blocks += 1;
            continue;
        }
        result.kraken_blocks += 1;
        let mut payload = vec![0u8; block.comp as usize];
        outer_read::read_outer(
            &mut handle,
            path,
            pfs_offset,
            image_map,
            block.on_disk,
            &mut payload,
        )?;
        let census = inspect_block(
            &payload,
            block.flags,
            block.even_comp,
            block.uncomp as usize,
        )
        .map_err(|status| {
            Error::new(
                path,
                block.on_disk,
                "Kraken entropy census",
                Reason::UnsupportedFeature(format!(
                    "{status} at inner logical {:#x}, flags {:#x}",
                    block.logical, block.flags
                )),
            )
        })?;
        for (total, count) in result.entropy.arrays.iter_mut().zip(census.arrays) {
            *total += count;
        }
        blocks.push(*block);
        found.push(census);
    }
    result.files = census_files::assign(files, &blocks, &found);
    Ok(result)
}
