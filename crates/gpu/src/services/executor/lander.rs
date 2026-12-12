//! The thread that lands each put-off write when its batch is done on the device, and raises
//! its interrupt then (docs/waves/FPS2-FL.md step 2), as the console's GPU does when its end
//! of pipe is reached. Without it a write lands only when a run next asks (a dispatch, a
//! buffer's end), and its interrupt is raised when that run's submission ends: the guest
//! waits for it meanwhile. A run still lands the writes its own reads and writes reach
//! (`deferred.rs`); the lock they share keeps the packets' order (`deferred_shared.rs`).

use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use os::{GraphicsEvent, GraphicsEvents, GuestAccess};

use super::Executor;
use super::deferred::{Pending, Shared};
use crate::constants::opcodes::END_OF_PIPE_EVENT;
use crate::model::Error;

const NAME: &str = "gpu-labels";
/// Between two looks at a proof that is not done yet. A look takes the proof's lock for no
/// longer than the look: a wait there would hold it, and the recording thread asks too.
const LOOK: Duration = Duration::from_micros(200);

pub(super) struct Lander {
    pending: Pending,
    memory: Arc<dyn GuestAccess>,
    events: GraphicsEvents,
    thread: Option<JoinHandle<()>>,
}

impl Lander {
    fn start(
        pending: Pending,
        memory: Arc<dyn GuestAccess>,
        events: GraphicsEvents,
    ) -> Result<Self, Error> {
        pending.start();
        let serving = (
            Arc::clone(&pending),
            Arc::clone(&memory),
            Arc::clone(&events),
        );
        let thread = std::thread::Builder::new()
            .name(NAME.to_owned())
            .spawn(move || serve(&serving.0, &*serving.1, &serving.2))
            .map_err(|error| Error::Driver(format!("the {NAME} thread did not start: {error}")))?;
        Ok(Self {
            pending,
            memory,
            events,
            thread: Some(thread),
        })
    }
}

impl Lander {
    /// Whether the thread still lands the writes: it ends on a failure.
    pub(super) fn serving(&self) -> bool {
        self.thread.as_ref().is_some_and(|it| !it.is_finished())
    }
}

impl Drop for Lander {
    fn drop(&mut self) {
        self.pending.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Lands the oldest put-off write once its proof says its batch is done, then the next. A
/// failure ends the thread: the write is still put off, and the run that lands it reports it.
fn serve(pending: &Shared, memory: &dyn GuestAccess, events: &GraphicsEvents) {
    while let Some((serial, done)) = pending.oldest() {
        // A proof that asks for shorter looks (a label's event) is looked at as the device
        // passes it: yielding first, then sleeping its look.
        let (look, mut yields) = done.look().map_or((LOOK, 0), |look| (look, 64));
        while !done.is_done() && pending.still_oldest(serial) {
            if yields > 0 {
                yields -= 1;
                std::thread::yield_now();
            } else {
                std::thread::sleep(look);
            }
        }
        let landed = pending.land_oldest(serial, memory);
        let raised = landed.and_then(|landed| match landed {
            Some(true) => {
                let ident = END_OF_PIPE_EVENT;
                let raised = events(GraphicsEvent::EndOfPipe { ident });
                raised.map_err(|error| Error::Driver(error.to_string()))
            }
            _ => Ok(()),
        });
        if let Err(error) = raised {
            eprintln!("{NAME}: {error}; the runs land the put-off writes from here on");
            return;
        }
    }
}

impl Executor {
    /// From here on each put-off write lands when its batch is done, with no run asking, and
    /// its interrupt goes to `events` then; `memory` is the guest's, as the runs are given it.
    /// Asked again with the same two, it does nothing.
    pub fn land_as_done(
        &mut self,
        memory: &Arc<dyn GuestAccess>,
        events: &GraphicsEvents,
    ) -> Result<(), Error> {
        let same =
            |held: &Lander| Arc::ptr_eq(&held.memory, memory) && Arc::ptr_eq(&held.events, events);
        if self.lander.as_ref().is_some_and(same) {
            return Ok(());
        }
        // The one before ends first: one thread lands at a time.
        self.lander = None;
        let pending = Arc::clone(&self.pending);
        let started = Lander::start(pending, Arc::clone(memory), Arc::clone(events))?;
        self.lander = Some(started);
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/lander.rs"]
mod tests;
