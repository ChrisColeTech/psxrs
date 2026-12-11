//! The window as `os::GuestSections`: the device imports guest memory by address. The window is
//! one reservation committed in place, so its committed runs are its sections and a run's handle
//! is its own first byte in this process. `generation` moves on every map, unmap and protect.

use std::sync::atomic::Ordering;

use os::sections::{GuestSection, GuestSections};

use super::Access;

impl GuestSections for Access {
    fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// The committed runs the guest mapped for its GPU (`Protections::gpu_runs`): the console's
    /// GPU reaches no other memory, and the device makes everything it imports resident for
    /// every submission, so the rest (the image, stacks, CPU-only memory) is never imported.
    fn live(&self) -> Vec<GuestSection> {
        let runs = crate::services::platform::committed_runs(self.image.base, self.image.bound);
        let gpu = self.protections.gpu_runs().unwrap_or_default();
        let section = |(address, size)| GuestSection {
            address,
            size,
            offset: address,
            serial: 0,
        };
        within(&runs, &gpu).into_iter().map(section).collect()
    }

    fn open(&self, section: &GuestSection) -> Result<u64, String> {
        let end = section.address.checked_add(section.size);
        if end.is_none_or(|end| end > self.image.bound) {
            return Err(format!("no section at {:#x}", section.address));
        }
        Ok(self.image.base as u64 + section.address)
    }
}

/// The parts of `runs` inside `gpu`; both are sorted and neither overlaps itself.
fn within(runs: &[(u64, u64)], gpu: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let mut parts = Vec::new();
    let mut next = 0;
    for &(start, bytes) in runs {
        let end = start + bytes;
        while next < gpu.len() && gpu[next].0 + gpu[next].1 <= start {
            next += 1;
        }
        let meeting = gpu[next..].iter().take_while(|(first, _)| *first < end);
        for &(first, length) in meeting {
            let (from, to) = (first.max(start), (first + length).min(end));
            if from < to {
                parts.push((from, to - from));
            }
        }
    }
    parts
}

impl Access {
    /// Tells the device the window's sections may have changed.
    pub(super) fn moved(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
#[path = "tests/sections.rs"]
mod tests;
