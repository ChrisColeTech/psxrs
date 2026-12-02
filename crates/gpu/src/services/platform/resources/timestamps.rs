//! Two timestamps around everything a command buffer records: the GPU's own time for a submit.
//! Vulkan 1.3, "Timestamp Queries": a queue family whose `timestampValidBits` is 0 can't write
//! them (VUID-vkCmdWriteTimestamp-timestampValidBits-00829), so it gets none, and its time is
//! not measured rather than 0.

use std::time::Duration;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

pub(super) struct Timestamps {
    pool: vk::QueryPool,
    valid_bits: u32,
    /// Nanoseconds per tick.
    period: f32,
}

impl Timestamps {
    /// `None` when the queue family can't write timestamps.
    pub fn create(context: &Context) -> Result<Option<Self>, Error> {
        // SAFETY: the physical device belongs to this instance.
        let families = unsafe {
            let instance = &context.instance;
            instance.get_physical_device_queue_family_properties(context.physical)
        };
        let family = families.get(context.queue_family as usize);
        let valid_bits = family.map_or(0, |family| family.timestamp_valid_bits);
        if valid_bits == 0 {
            return Ok(None);
        }
        let info = vk::QueryPoolCreateInfo::default()
            .query_type(vk::QueryType::TIMESTAMP)
            .query_count(2);
        // SAFETY: the info has no chained structures; the owner destroys the pool.
        let pool = unsafe { context.device.create_query_pool(&info, None) }
            .map_err(|error| vk_error("timestamp query-pool creation", error))?;
        let period = context.properties.limits.timestamp_period;
        Ok(Some(Self {
            pool,
            valid_bits,
            period,
        }))
    }

    /// The first command of a recording, outside any render pass: both queries become
    /// unavailable, and the first is written when the commands start.
    pub fn start(&self, device: &ash::Device, buffer: vk::CommandBuffer) {
        let top = vk::PipelineStageFlags::TOP_OF_PIPE;
        // SAFETY: the buffer is recording and in no render pass; the pool has two queries.
        unsafe {
            device.cmd_reset_query_pool(buffer, self.pool, 0, 2);
            device.cmd_write_timestamp(buffer, top, self.pool, 0);
        }
    }

    /// The last command: the second is written when everything before it has finished.
    pub fn stop(&self, device: &ash::Device, buffer: vk::CommandBuffer) {
        let bottom = vk::PipelineStageFlags::BOTTOM_OF_PIPE;
        // SAFETY: the buffer is recording; the query was reset by `start` in this recording.
        unsafe { device.cmd_write_timestamp(buffer, bottom, self.pool, 1) };
    }

    /// The time between them. **Only after the submit's fence was waited for**, which makes
    /// both available, so no `WAIT` is needed. `None` when they can't be read.
    pub fn read(&self, device: &ash::Device) -> Option<Duration> {
        let mut ticks = [0_u64; 2];
        let flags = vk::QueryResultFlags::TYPE_64;
        // SAFETY: two 64-bit values fit `ticks`; the queries were written by the waited
        // submit.
        let read = unsafe { device.get_query_pool_results(self.pool, 0, &mut ticks, flags) };
        read.ok()?;
        Some(elapsed(ticks, self.valid_bits, self.period))
    }

    /// Releases the pool. **Nothing that uses it may be running.**
    pub fn destroy(&self, device: &ash::Device) {
        // SAFETY: the owner's submissions were all waited for.
        unsafe { device.destroy_query_pool(self.pool, None) };
    }
}

/// The time from `start` to `end`, of which only the low `valid_bits` (1 to 64) are valid and
/// which may wrap, at `period` nanoseconds a tick.
pub(super) fn elapsed([start, end]: [u64; 2], valid_bits: u32, period: f32) -> Duration {
    let mask = u64::MAX >> (64 - valid_bits.clamp(1, 64));
    let ticks = end.wrapping_sub(start) & mask;
    Duration::from_nanos((ticks as f64 * f64::from(period)).round() as u64)
}

#[cfg(test)]
#[path = "tests/timestamps.rs"]
mod tests;
