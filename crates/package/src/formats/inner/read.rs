//! Reading the inner image's logical bytes (docs/02 section 2.10): block lookup, the sparse /
//! stored / Kraken decode of one block, and positional reads across blocks. Block bytes reach
//! the image through a closure (the service reads the outer file).

use super::InnerImage;
use crate::formats::kraken;
use crate::model::error::{Error, Reason};

/// Reads one block's stored bytes from `pfs_image.dat` (the service's positional reader).
pub(crate) type ReadBlock<'a> = dyn FnMut(u64, usize) -> Result<Vec<u8>, Error> + 'a;

impl InnerImage {
    /// Reads logical bytes of the image, decoding blocks through `read_block`.
    pub fn read_at(
        &self,
        logical: u64,
        buf: &mut [u8],
        read_block: &mut ReadBlock<'_>,
    ) -> Result<(), Error> {
        let file = "pfs_image.dat";
        let mut done = 0usize;
        while done < buf.len() {
            let pos = logical.saturating_add(done as u64);
            let index = self
                .find_block(pos)
                .ok_or_else(|| Error::new(file, pos, "logical offset", Reason::FieldOutOfRange))?;
            let block = self.blocks[index];
            let within = (pos - block.logical) as usize;
            let take = (block.uncomp as usize - within).min(buf.len() - done);
            if take == 0 {
                return Err(Error::new(
                    file,
                    pos,
                    "logical offset",
                    Reason::FieldOutOfRange,
                ));
            }
            let decoded = self.decode_block(index, read_block)?;
            buf[done..done + take].copy_from_slice(&decoded[within..within + take]);
            done += take;
        }
        Ok(())
    }

    pub(crate) fn find_block(&self, logical: u64) -> Option<usize> {
        let at = self
            .blocks
            .partition_point(|block| block.logical + u64::from(block.uncomp) <= logical);
        self.blocks
            .get(at)
            .filter(|block| block.logical <= logical)
            .map(|_| at)
    }

    /// Decodes one block: sparse zeros, a stored copy, or Kraken through the entropy stack.
    pub(crate) fn decode_block(
        &self,
        index: usize,
        read_block: &mut ReadBlock<'_>,
    ) -> Result<Vec<u8>, Error> {
        let block = self.blocks[index];
        if block.comp == 0 {
            return Ok(vec![0u8; block.uncomp as usize]);
        }
        let payload = read_block(block.on_disk, block.comp as usize)?;
        if payload.len() == block.uncomp as usize {
            return Ok(payload);
        }
        let mut out = vec![0u8; block.uncomp as usize];
        kraken::decode_block(&payload, block.flags, block.even_comp, &mut out).map_err(
            |status| {
                Error::new(
                    "pfs_image.dat",
                    block.logical,
                    "inner block",
                    Reason::UnsupportedFeature(format!(
                        "{status} in the block at logical {:#x} (stored at {:#x}, {} -> {} \
                         bytes, flags {:#x}, split {})",
                        block.logical,
                        block.on_disk,
                        block.comp,
                        block.uncomp,
                        block.flags,
                        block.even_comp
                    )),
                )
            },
        )?;
        Ok(out)
    }
}
