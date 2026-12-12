//! What a submission of the stream waits for and signals (`queue.rs`): its own semaphores, if
//! any, and the stream's timeline: the first batch waits for the value before it, and the main
//! batch signals its own. A binary semaphore's value is not read (0).

use ash::vk;

use crate::services::platform::queue::Chain;

pub(super) struct Parts {
    pub first_waits: Vec<vk::Semaphore>,
    pub first_values: Vec<u64>,
    pub first_stages: Vec<vk::PipelineStageFlags>,
    pub waits: Vec<vk::Semaphore>,
    pub wait_values: Vec<u64>,
    pub stages: Vec<vk::PipelineStageFlags>,
    pub signals: Vec<vk::Semaphore>,
    pub signal_values: Vec<u64>,
}

impl Parts {
    /// With an early batch, it waits for the timeline and the main one for `wait` alone.
    pub fn of(
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
        (timeline, before, after): Chain,
        early: bool,
        chained: bool,
    ) -> Self {
        let mut parts = Self {
            first_waits: Vec::new(),
            first_values: Vec::new(),
            first_stages: Vec::new(),
            waits: Vec::new(),
            wait_values: Vec::new(),
            stages: Vec::new(),
            signals: vec![timeline],
            signal_values: vec![after],
        };
        // Chained, the driver orders it after the one before it (`Queue::chained`): it only
        // signals, for the host's looks (`completion.rs`, `timeline_reached`).
        if chained {
            return parts.with_binary(wait, signal);
        }
        let all = vk::PipelineStageFlags::ALL_COMMANDS;
        if early {
            parts.first_waits.push(timeline);
            parts.first_values.push(before);
            parts.first_stages.push(all);
        } else {
            parts.waits.push(timeline);
            parts.wait_values.push(before);
            parts.stages.push(all);
        }
        parts.with_binary(wait, signal)
    }

    /// With the main batch's own binary semaphores: one it waits for, one it signals.
    fn with_binary(mut self, wait: Option<vk::Semaphore>, signal: Option<vk::Semaphore>) -> Self {
        if let Some(wait) = wait {
            self.waits.push(wait);
            self.wait_values.push(0);
            self.stages.push(vk::PipelineStageFlags::ALL_COMMANDS);
        }
        if let Some(signal) = signal {
            self.signals.push(signal);
            self.signal_values.push(0);
        }
        self
    }
}

#[cfg(test)]
#[path = "tests/command_chain.rs"]
mod tests;
