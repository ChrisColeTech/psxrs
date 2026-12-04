//! A batch sent through the recorder's queue (`recorder.rs`): its `Done` waits first for the
//! queue to send the batch, then for the batch itself.

use std::sync::{Arc, Mutex};

use crate::model::Error;
use crate::services::command_thread::CommandThread;
use crate::services::completion::{Completion, Done};

pub(super) struct Sent {
    pub thread: Arc<CommandThread>,
    /// The device's own answer once the queue has sent it: `None` until then.
    pub done: Mutex<Option<Option<Done>>>,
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
}
