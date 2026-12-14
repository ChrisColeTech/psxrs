//! One optional observer, installed and removed under the drain's existing locks.
//! Never infer publication from progress: failed and discarded jobs also advance ended.

use std::time::Instant;

use super::{CommandThread, Drain, Queue};
use os::RegistryError;

#[derive(Default)]
pub(super) struct Watch {
    target: u64,
    through: u64,
    start: Option<Instant>,
    target_end: Option<Instant>,
    snapshot_end: Option<Instant>,
    later_jobs: u64,
    later_ns: u128,
}

impl Queue {
    pub(super) fn observe_start(&mut self) {
        if let Some(watch) = &mut self.watch
            && self.ended >= watch.target
            && self.ended < watch.through
        {
            watch.start = Some(Instant::now());
        }
    }

    pub(super) fn observe_end(&mut self) {
        let Some(watch) = &mut self.watch else { return };
        if self.ended < watch.target || self.ended > watch.through || self.stopped {
            return;
        }
        let now = Instant::now();
        if self.ended == watch.target {
            watch.target_end = Some(now);
        } else if let Some(start) = watch.start.take() {
            watch.later_ns += (now - start).as_nanos();
            watch.later_jobs += 1;
        }
        if self.ended == watch.through {
            watch.snapshot_end = Some(now);
        }
    }
}

impl Drain {
    fn snapshot(&mut self, queue: &mut Queue, ticket: Option<u64>) {
        self.sampled = true;
        self.snapshot = queue.queued;
        self.checked = queue.ended;
        self.status(queue);
        let Some(target) = ticket else { return };
        if self.inline || self.failed || self.stopped || self.checked >= self.snapshot {
            return;
        }
        if queue.watch.is_some() {
            self.busy = true;
            return;
        }
        self.watching = true;
        queue.watch = Some(Watch {
            target,
            through: self.snapshot,
            ..Watch::default()
        });
    }

    fn status(&mut self, queue: &Queue) {
        self.stopped = queue.stopped;
        self.failed = queue.failed.is_some();
        self.dropped = queue.dropped;
    }

    pub(super) fn returned(&mut self, queue: &mut Queue) {
        self.returned = true;
        self.ended = queue.ended;
        self.status(queue);
        if self.watching
            && let Some(watch) = queue.watch.take()
        {
            self.target_end = watch.target_end;
            self.snapshot_end = watch.snapshot_end;
            self.later_ns = watch.later_ns;
            self.later_jobs = watch.later_jobs;
        }
    }
}

impl CommandThread {
    #[cfg(test)]
    pub(crate) fn watching(&self) -> bool {
        self.shared.queue.lock().unwrap().watch.is_some()
    }

    #[cfg(test)]
    pub(crate) fn poison_stopped_queue(&self) {
        self.stop();
        let _ = std::panic::catch_unwind(|| {
            let _queue = self.shared.queue.lock().unwrap();
            panic!("queue poison fixture");
        });
    }

    /// Waits while more than `ahead` frames are queued or running.
    pub fn wait_ahead(&self, ahead: usize) -> Result<(), RegistryError> {
        self.wait_until(|queue| queue.frames <= ahead, None)
    }

    /// Wait for jobs queued before the call, not for emptiness: later arrivals
    /// must not extend the predicate.
    pub fn drain(&self) -> Result<(), RegistryError> {
        let before = self.shared.lock()?.queued;
        self.wait_until(|queue| queue.ended >= before, None)
    }

    pub(crate) fn observed_drain(
        &self,
        observation: Option<(Option<u64>, &mut Drain)>,
    ) -> Result<(), RegistryError> {
        let Some((ticket, sample)) = observation else {
            return self.drain();
        };
        sample.inline = self.on_thread();
        sample.snapshot(&mut *self.shared.lock()?, ticket);
        let before = sample.snapshot;
        self.wait_until(|queue| queue.ended >= before, Some(sample))
    }
}

#[test]
fn recorder_cost_second_observer_cannot_take_the_first_snapshot() {
    let mut queue = Queue {
        queued: 3,
        ..Queue::default()
    };
    let mut first = Drain::default();
    first.snapshot(&mut queue, Some(1));
    queue.queued += 1;
    let mut second = Drain::default();
    second.snapshot(&mut queue, Some(2));
    assert!(second.busy);
    for _ in 0..4 {
        queue.observe_start();
        queue.ended += 1;
        queue.observe_end();
    }
    second.returned(&mut queue);
    assert_eq!(second.snapshot, 4);
    assert_eq!(second.later_jobs, 0);
    assert!(second.snapshot_end.is_none());
    first.returned(&mut queue);
    assert_eq!((first.snapshot, first.ended), (3, 4));
    assert_eq!(first.later_jobs, 2);
    assert!(first.snapshot_end.is_some());
    assert!(queue.watch.is_none());
}
