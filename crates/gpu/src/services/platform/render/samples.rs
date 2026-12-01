//! Exactly how many samples a draw passes. With one rectangle, whose two triangles never share
//! a pixel, the count says whether it covers a whole surface.

use std::sync::Arc;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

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
        // one query isn't in use: every draw is waited for.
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

impl Drop for Samples {
    fn drop(&mut self) {
        // SAFETY: the pool is owned here, and its draw was waited for.
        unsafe { self.context.device.destroy_query_pool(self.pool, None) };
    }
}
