//! How many triangles a rectangle list's geometry stage made. It makes none of three vertices
//! that aren't a rectangle's (`formats::rectangles`). The draw stops by name then, instead of
//! leaving them out silently.

use std::sync::Arc;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use crate::services::renderer::request::DrawRequest;

/// What each rectangle is drawn as, and how many vertices the title gives for it.
const TRIANGLES: u64 = 2;
const VERTICES: u64 = 3;

pub(super) struct Count {
    context: Arc<Context>,
    pool: vk::QueryPool,
    /// How many rectangles the draw has.
    rectangles: u64,
}

impl Count {
    /// The count of a draw that makes rectangles, or `None` for any other.
    pub fn create(context: &Arc<Context>, request: &DrawRequest) -> Result<Option<Self>, Error> {
        if request.geometry.is_none() {
            return Ok(None);
        }
        if !context.supported.rectangles {
            return Err(Error::Unsupported(
                "a rectangle list, which needs geometry shaders and pipeline statistics, on \
                 this device"
                    .to_owned(),
            ));
        }
        let info = vk::QueryPoolCreateInfo::default()
            .query_type(vk::QueryType::PIPELINE_STATISTICS)
            .query_count(1)
            .pipeline_statistics(vk::QueryPipelineStatisticFlags::GEOMETRY_SHADER_PRIMITIVES);
        // SAFETY: the info has no pointers and the feature is on; released in Drop.
        let pool = unsafe { context.device.create_query_pool(&info, None) }
            .map_err(|error| vk_error("query-pool creation", error))?;
        Ok(Some(Self {
            context: Arc::clone(context),
            pool,
            rectangles: u64::from(request.count) / VERTICES * u64::from(request.instances),
        }))
    }

    /// Records the count's start, outside rendering.
    pub fn begin(&self, buffer: vk::CommandBuffer) {
        let (device, none) = (&self.context.device, vk::QueryControlFlags::empty());
        // SAFETY: the buffer is recording outside rendering, and the pool's one query isn't
        // in use: every draw is waited for.
        unsafe {
            device.cmd_reset_query_pool(buffer, self.pool, 0, 1);
            device.cmd_begin_query(buffer, self.pool, 0, none);
        }
    }

    /// Records the count's end, after rendering.
    pub fn end(&self, buffer: vk::CommandBuffer) {
        // SAFETY: the buffer is recording outside rendering, where the query began.
        unsafe { self.context.device.cmd_end_query(buffer, self.pool, 0) };
    }

    /// Checks that a finished draw made every one of its rectangles.
    pub fn check(&self) -> Result<(), Error> {
        let mut made = [0u64];
        let flags = vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT;
        // SAFETY: the draw that ended the query has finished, and its result is one 64-bit
        // number.
        unsafe {
            let device = &self.context.device;
            device.get_query_pool_results(self.pool, 0, &mut made, flags)
        }
        .map_err(|error| vk_error("query result", error))?;
        let rectangles = self.rectangles;
        if made == [rectangles * TRIANGLES] {
            return Ok(());
        }
        Err(Error::Unsupported(format!(
            "a rectangle list whose vertices aren't all rectangles with one corner and equal, \
             positive w: {rectangles} rectangles made {} triangles, not {}",
            made[0],
            rectangles * TRIANGLES
        )))
    }
}

impl Drop for Count {
    fn drop(&mut self) {
        // SAFETY: the pool is owned here, and its draw was waited for.
        unsafe { self.context.device.destroy_query_pool(self.pool, None) };
    }
}
