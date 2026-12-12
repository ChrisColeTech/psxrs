//! Two timestamps around everything a command buffer records: the GPU's own time for a submit.
//! Vulkan 1.3, "Timestamp Queries": a queue family whose `timestampValidBits` is 0 can't write
//! them (VUID-vkCmdWriteTimestamp-timestampValidBits-00829), so it gets none, and its time is
//! not measured rather than 0.

use std::time::Duration;

use ash::vk;

use super::timestamp_pools::Pair;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

pub(super) struct Timestamps {
    /// Its two queries, of a pool the device's `Context` keeps (`timestamp_pools.rs`).
    pair: Pair,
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
        let make = |queries| {
            let info = vk::QueryPoolCreateInfo::default()
                .query_type(vk::QueryType::TIMESTAMP)
                .query_count(queries);
            // SAFETY: the info has no chained structures; `destroy` destroys the pool when
            // its last pair is given back.
            unsafe { context.device.create_query_pool(&info, None) }
                .map_err(|error| vk_error("timestamp query-pool creation", error))
        };
        let pair = context.timestamps.claim(make)?;
        let period = context.properties.limits.timestamp_period;
        Ok(Some(Self {
            pair,
            valid_bits,
            period,
        }))
    }

    /// The first command of a recording, outside any render pass: both queries become
    /// unavailable, and the first is written when the commands start.
    pub fn start(&self, device: &ash::Device, buffer: vk::CommandBuffer) {
        let top = vk::PipelineStageFlags::TOP_OF_PIPE;
        let Pair { pool, first } = self.pair;
        // SAFETY: the buffer is recording and in no render pass; the pair's two queries are
        // the pool's, and no other recording uses them.
        unsafe {
            device.cmd_reset_query_pool(buffer, pool, first, 2);
            device.cmd_write_timestamp(buffer, top, pool, first);
        }
    }

    /// The last command: the second is written when everything before it has finished.
    pub fn stop(&self, device: &ash::Device, buffer: vk::CommandBuffer) {
        let bottom = vk::PipelineStageFlags::BOTTOM_OF_PIPE;
        // SAFETY: the buffer is recording; the query was reset by `start` in this recording.
        unsafe { device.cmd_write_timestamp(buffer, bottom, self.pair.pool, self.pair.first + 1) };
    }

    /// The time between them. **Only after the submit's fence was waited for**, which makes
    /// both available, so no `WAIT` is needed. `None` when they can't be read.
    pub fn read(&self, device: &ash::Device) -> Option<Duration> {
        let mut ticks = [0_u64; 2];
        let flags = vk::QueryResultFlags::TYPE_64;
        let Pair { pool, first } = self.pair;
        // SAFETY: two 64-bit values fit `ticks`; the queries were written by the waited
        // submit.
        let read = unsafe { device.get_query_pool_results(pool, first, &mut ticks, flags) };
        read.ok()?;
        Some(elapsed(ticks, self.valid_bits, self.period))
    }

    /// Both, in device nanoseconds, as `read` reads them: where the work began and ended on
    /// the device's clock (`gpu_gaps.rs`). `None` when they can't be read.
    pub fn ends(&self, device: &ash::Device) -> Option<[u64; 2]> {
        let mut ticks = [0_u64; 2];
        let flags = vk::QueryResultFlags::TYPE_64;
        let Pair { pool, first } = self.pair;
        // SAFETY: as `read`'s: two 64-bit values, written by the waited submit.
        let read = unsafe { device.get_query_pool_results(pool, first, &mut ticks, flags) };
        read.ok()?;
        let mask = u64::MAX >> (64 - self.valid_bits.clamp(1, 64));
        let ns = |tick: u64| ((tick & mask) as f64 * f64::from(self.period)) as u64;
        Some(ticks.map(ns))
    }

    /// Gives the pair back, and destroys its pool when that was the last pair in use.
    /// **Nothing that uses the pair may be running.**
    pub fn destroy(&self, context: &Context) {
        if let Some(pool) = context.timestamps.release(self.pair) {
            // SAFETY: the pool is out of the context's list, so nobody else has it, and
            // every owner of one of its pairs waited for its submissions before giving it
            // back.
            unsafe { context.device.destroy_query_pool(pool, None) };
        }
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
