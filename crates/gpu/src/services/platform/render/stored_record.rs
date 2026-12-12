//! Drawing a request whose pixel program stores to an image, and reading its image back
//! (`stored.rs`): the draws before it are done, it runs to its end, and its storage image is
//! read back so the caller can fill guest memory (`renderer/execution.rs`, docs/waves/M7.md §20).

use super::super::RenderDevice;
use super::stored_read;
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::renderer::request::{DrawRequest, StoredBack};

impl RenderDevice {
    /// Draws one request whose pixel program stores texels to an image, and answers the texels
    /// to write back: the draws before it are done, this one runs to its end, and its storage
    /// image is read back so the caller can fill guest memory with it. No batch holds the
    /// image: nothing else may sample it before the memory does.
    pub fn record_stored(&mut self, request: &DrawRequest) -> Result<Vec<StoredBack>, Error> {
        let traced = crate::services::renderer::draw_trace::print(request);
        self.finish(Flush::Alone)?;
        self.add(request, None)?;
        let made = std::mem::take(&mut self.stored_made);
        self.end_batch(Flush::Alone)?;
        if crate::services::renderer::draw_trace::traced() {
            eprintln!("draw trace {traced}: finished");
        }
        let mut backs = Vec::with_capacity(made.len());
        for (texture, key, mut image) in made {
            let texel = u64::from(texture.surface()?.element_bytes);
            let levels = stored_read::read_levels(self, &mut image, &key, texel)?;
            backs.push((texture, levels));
        }
        Ok(backs)
    }
}

#[cfg(test)]
#[path = "tests/stored_target_batch.rs"]
mod tests;
