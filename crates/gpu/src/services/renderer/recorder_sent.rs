//! A batch sent through the recorder's queue (`recorder.rs`): its `Done` waits first for the
//! queue to send the batch, then for the batch itself.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::{Recorder, locked};
use crate::model::Error;
use crate::services::command_thread::CommandThread;
use crate::services::completion::{Completion, Done};
use crate::services::flushes::Flush;
use crate::services::measured::dispatch_cost::recorder_cost::{self, Probe, Trace};
use os::RegistryError;

impl Recorder {
    /// Sends the draws so far; their `Done` waits for the queue to send them, then for them.
    pub fn send(&self, why: Flush) -> Result<Option<Done>, Error> {
        self.send_observed(why, |_| {})
    }

    pub(in super::super) fn send_observed(
        &self,
        why: Flush,
        observe: impl FnOnce(&Option<Arc<Trace>>),
    ) -> Result<Option<Done>, Error> {
        self.quiet()?;
        let device = Arc::clone(&self.device);
        let sent = Sent::enqueue(&self.thread, move |answer| {
            let mut device = locked(&device).map_err(|error| error.into_registry("send"))?;
            let done = device
                .send(why)
                .map_err(|error| error.into_registry("send"))?;
            answer.publish(done);
            Ok(())
        })?;
        observe(&sent.trace);
        Ok(Some(Done::new(sent, 0)))
    }
}

pub(super) struct Sent {
    pub thread: Arc<CommandThread>,
    /// The device's own answer once the queue has sent it: `None` until then.
    pub done: Mutex<Option<Option<Done>>>,
    pub trace: Option<Arc<Trace>>,
}

impl Sent {
    pub(super) fn enqueue(
        thread: &Arc<CommandThread>,
        send: impl FnOnce(&Self) -> Result<(), RegistryError> + Send + 'static,
    ) -> Result<Arc<Self>, RegistryError> {
        let sent = Arc::new(Self {
            thread: Arc::clone(thread),
            done: Mutex::new(None),
            trace: recorder_cost::enabled().then(Arc::default),
        });
        let answer = Arc::clone(&sent);
        let ticket = thread.push_ticket(Box::new(move || {
            if let Some(trace) = &answer.trace {
                let _ = trace.start.set(Instant::now());
            }
            send(&answer)
        }))?;
        if let Some(trace) = &sent.trace {
            let _ = trace.ticket.set(ticket);
        }
        Ok(sent)
    }

    pub(super) fn publish(&self, done: Option<Done>) {
        if let Ok(mut held) = self.done.lock() {
            *held = Some(done);
            if let Some(trace) = &self.trace {
                let _ = trace.published.set(Instant::now());
            }
        } else if let Some(trace) = &self.trace {
            trace.poison.store(true, Ordering::Relaxed);
        }
    }
}

impl Completion for Sent {
    fn wait(&self, _: u64) -> Result<(), Error> {
        let sent = || {
            let held = self.done.lock();
            held.map(|it| it.clone())
                .map_err(|_| Error::Driver("the recorder's lock is poisoned".into()))
        };
        let done = match sent()? {
            Some(done) => done,
            None => {
                // Not sent yet: what was queued before it, and it, are sent by the end of
                // the queue. A failure or a stop there is this batch's.
                self.thread.drain()?;
                sent()?.ok_or_else(|| Error::Driver("a queued batch was never sent".into()))?
            }
        };
        done.map_or(Ok(()), |done| done.wait())
    }

    /// Waits for the recording thread to send the batch, not for the device.
    fn sent(&self, _: u64) -> Result<(), Error> {
        let mut probe = Probe::new(&self.trace, true);
        let sent = self.done.lock().map(|held| held.is_some());
        probe.checked(matches!(sent, Ok(true)), sent.is_err());
        match sent {
            Ok(true) => Ok(()),
            _ => probe
                .drain(|sample| self.thread.observed_drain(sample))
                .map_err(Error::from),
        }
    }

    /// Sent by the queue, and done on the device (or failed, or a lock that can't say: then
    /// `wait` decides).
    fn is_done(&self, _: u64) -> bool {
        match self.done.lock() {
            Ok(held) => match &*held {
                None => false,
                Some(done) => done.as_ref().is_none_or(Done::is_done),
            },
            Err(_) => true,
        }
    }
}
