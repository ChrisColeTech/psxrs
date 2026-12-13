//! PSXRS_DIAG_CROSSINGS=1. Per stream, no buffer owners or completion tickets.
//! The memory cache and stream share the observer. Never take flight from inside it.

use super::wave_stream::WaveStream;
use crate::constants::overlap::{CROSSING_DETAILS, LANE_STRADDLES};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

#[path = "wave_crossing_report.rs"]
mod report;

#[derive(Clone, Default)]
pub(super) struct Observer(Option<Arc<Mutex<Trace>>>);

impl Observer {
    pub fn new() -> Self {
        if std::env::var("PSXRS_DIAG_CROSSINGS").is_ok_and(|it| it == "1") {
            eprintln!("crossings: enabled detail-limit={CROSSING_DETAILS}");
            Self(Some(Arc::default()))
        } else {
            Self::default()
        }
    }

    pub fn enabled(&self) -> bool {
        self.0.is_some()
    }

    pub fn with(&self, observe: impl FnOnce(&mut Trace)) {
        if let Some(trace) = &self.0 {
            observe(&mut trace.lock().unwrap_or_else(PoisonError::into_inner));
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Stamp {
    pub run: u64,
    pub full: u64,
    pub busy: bool,
}

impl WaveStream {
    pub fn stamp(&self) -> Stamp {
        Stamp {
            run: self.opened,
            full: self.retired,
            busy: self.in_flight(),
        }
    }

    pub fn used_import(&self, buffer: vk::Buffer, address: u64, bytes: u64) {
        self.crossings
            .with(|t| t.used(buffer, address, bytes, self.stamp()));
    }
}

#[derive(Debug)]
struct Import {
    buffer: vk::Buffer,
    end: u64,
    last: Option<Stamp>,
    fence: Option<(vk::Fence, u64)>,
}

#[derive(Default, Debug)]
struct Counts {
    installs: u64,
    used: u64,
    replacements: u64,
    turnovers: u64,
    displaced: u64,
    retained: u64,
    sole_since_full: u64,
    idle_since_use: u64,
    unmapped: u64,
    waits: u64,
    empty_reads: u64,
    failed: u64,
    gaps: u64,
}

#[derive(Default)]
pub(super) struct Trace {
    live: BTreeMap<u64, Import>,
    counts: Counts,
    last: Stamp,
    last_wait: Option<report::Wait>,
}

impl Trace {
    pub fn missing_stream(&mut self) {
        self.counts.gaps += 1;
        if self.counts.gaps == 1 {
            self.report("missing stream");
        }
    }

    pub fn unmapped(&mut self) {
        self.counts.unmapped += self.live.len() as u64;
        self.live.clear();
    }

    pub fn install(&mut self, low: u64, bytes: u64, buffer: vk::Buffer, strong: usize, now: Stamp) {
        let end = low + bytes;
        if self.live.len() >= LANE_STRADDLES {
            self.counts.gaps += 1;
            self.live.clear();
        }
        let old = self.live.insert(
            low,
            Import {
                buffer,
                end,
                last: None,
                fence: None,
            },
        );
        self.counts.gaps += u64::from(old.is_some());
        self.counts.installs += 1;
        self.last = now;
        if self.counts.installs <= CROSSING_DETAILS {
            eprintln!("crossings: install {low:#x}..{end:#x} {buffer:?} strong={strong} {now:?}");
        }
    }

    pub fn used(&mut self, buffer: vk::Buffer, at: u64, bytes: u64, now: Stamp) {
        let Some((low, it)) = self
            .live
            .range_mut(..=at)
            .find(|(_, it)| it.buffer == buffer && at.saturating_add(bytes) <= it.end)
        else {
            return;
        };
        it.last = Some(now);
        it.fence = None;
        self.counts.used += 1;
        self.last = now;
        if self.counts.used.is_power_of_two() {
            eprintln!("crossings: use low={low:#x} {buffer:?} {at:#x}+{bytes} {now:?}");
            self.report("use");
        }
    }

    pub fn sent(&mut self, run: u64, fence: (vk::Fence, u64)) {
        for it in self.live.values_mut() {
            if it.last.is_some_and(|last| last.run == run) {
                it.fence = Some(fence);
            }
        }
    }

    pub fn turnover(&mut self) {
        self.counts.turnovers += 1;
    }

    pub fn displaced(&mut self, low: u64, strong: usize, replace: bool, now: Stamp) {
        let old = self.live.remove(&low);
        let c = &mut self.counts;
        c.gaps += u64::from(old.is_none());
        c.replacements += u64::from(replace);
        c.displaced += 1;
        c.retained += u64::from(now.busy);
        if old
            .as_ref()
            .and_then(|it| it.last)
            .is_some_and(|last| last.full == now.full)
        {
            c.sole_since_full += u64::from(strong == 1);
            c.idle_since_use += u64::from(!now.busy);
        }
        if c.displaced <= CROSSING_DETAILS {
            eprintln!(
                "crossings: displaced {low:#x} {old:?} replace={replace} strong={strong} \
                       retain={} {now:?}",
                now.busy
            );
        }
    }
}

#[cfg(test)]
#[path = "tests/wave_crossings.rs"]
mod tests;
