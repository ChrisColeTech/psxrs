//! Exactly how many samples a draw passes. With one rectangle, whose two triangles never share
//! a pixel, the count says whether it covers a whole surface.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::RenderDevice;
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::platform::context::{Context, vk_error};
use crate::services::renderer::request::DrawRequest;

pub(super) struct Samples {
    context: Arc<Context>,
    pool: vk::QueryPool,
}

impl Samples {
    /// `None` on a device that can't count them exactly.
    pub fn create(context: &Arc<Context>) -> Result<Option<Self>, Error> {
        if !context.supported.exact_samples {
            return Ok(None);
        }
        let info = vk::QueryPoolCreateInfo::default()
            .query_type(vk::QueryType::OCCLUSION)
            .query_count(1);
        // SAFETY: the info has no pointers; the pool is released in Drop.
        let pool = unsafe { context.device.create_query_pool(&info, None) }
            .map_err(|error| vk_error("query-pool creation", error))?;
        let context = Arc::clone(context);
        Ok(Some(Self { context, pool }))
    }

    /// Records the count's start, outside rendering.
    pub fn begin(&self, buffer: vk::CommandBuffer) {
        let (device, exact) = (&self.context.device, vk::QueryControlFlags::PRECISE);
        // SAFETY: the buffer is recording outside rendering, the feature is on, and the pool's
        // one query isn't in use: each counted draw owns its pool until its batch is retired.
        unsafe {
            device.cmd_reset_query_pool(buffer, self.pool, 0, 1);
            device.cmd_begin_query(buffer, self.pool, 0, exact);
        }
    }

    /// Records the count's end, after rendering.
    pub fn end(&self, buffer: vk::CommandBuffer) {
        // SAFETY: the buffer is recording outside rendering, where the query began.
        unsafe { self.context.device.cmd_end_query(buffer, self.pool, 0) };
    }

    /// The count of a finished draw.
    pub fn count(&self) -> Result<u64, Error> {
        let mut passed = [0u64];
        let flags = vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT;
        // SAFETY: the draw that ended the query has finished, and its result is one 64-bit
        // number.
        unsafe {
            let device = &self.context.device;
            device.get_query_pool_results(self.pool, 0, &mut passed, flags)
        }
        .map_err(|error| vk_error("query result", error))?;
        Ok(passed[0])
    }
}

/// The counts of counted draws whose batches have finished, by token, until they are taken. A
/// count is kept whatever ended its batch, so a counted draw may share a batch (P06).
#[derive(Default)]
pub(super) struct Counts {
    last: u64,
    done: HashMap<u64, Option<u64>>,
}

impl Counts {
    pub fn token(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    pub fn finished(&mut self, found: Vec<(u64, Option<u64>)>) {
        self.done.extend(found);
    }
}

impl RenderDevice {
    /// Records a draw whose samples are counted after the ones before it, in the open batch.
    /// Its count is there once that batch has finished, for any reason (`count`).
    pub fn record_counting(&mut self, request: &DrawRequest) -> Result<u64, Error> {
        let token = self.counts.token();
        self.add(request, Some(token))?;
        if self.batch.is_full() || self.held.memory.is_full() {
            self.finish(Flush::Full)?;
        }
        Ok(token)
    }

    /// The count of a counted draw whose batch has finished, once. `None` when the device can't
    /// count exactly, or the count wasn't kept (its batch hasn't finished, or was sent on the
    /// overlap path, which counted draws don't use): coverage is then not known.
    pub fn count(&mut self, token: u64) -> Option<u64> {
        self.counts.done.remove(&token).flatten()
    }
}

impl Drop for Samples {
    fn drop(&mut self) {
        // SAFETY: the pool is owned here, and its draw was waited for.
        unsafe { self.context.device.destroy_query_pool(self.pool, None) };
    }
}

#[cfg(test)]
#[path = "tests/counted_batches.rs"]
mod counted_batches;
