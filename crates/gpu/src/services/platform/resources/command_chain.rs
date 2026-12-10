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
    ) -> Self {
        let all = vk::PipelineStageFlags::ALL_COMMANDS;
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
        if early {
            parts.first_waits.push(timeline);
            parts.first_values.push(before);
            parts.first_stages.push(all);
        } else {
            parts.waits.push(timeline);
            parts.wait_values.push(before);
            parts.stages.push(all);
        }
        if let Some(wait) = wait {
            parts.waits.push(wait);
            parts.wait_values.push(0);
            parts.stages.push(all);
        }
        if let Some(signal) = signal {
            parts.signals.push(signal);
            parts.signal_values.push(0);
        }
        parts
    }
}
