//! A submission-specific proof. Waiting never resets or recycles its resource owners.
use crate::model::Error;
use std::sync::Arc;

pub trait Completion: Send + Sync {
    fn wait(&self, serial: u64) -> Result<(), Error>;

    /// Whether `wait` would return at once (done, or failed); waits for nothing. A completion
    /// that can't tell says it is done, so its `wait` decides.
    fn is_done(&self, _serial: u64) -> bool {
        true
    }

    /// Waits until the submission is on the device's queue, not until it ends: what is sent
    /// after this runs after it. A proof made at the submit has nothing to wait for.
    fn sent(&self, _serial: u64) -> Result<(), Error> {
        Ok(())
    }

    /// Whether this proof directly composes two submissions (diagnostic only).
    fn is_composed(&self) -> bool {
        false
    }

    /// How long a thread that looks for `is_done` again and again sleeps between looks, when
    /// this completion asks for a shorter one than the looker's own (an event's).
    fn look(&self) -> Option<std::time::Duration> {
        None
    }
}

#[derive(Clone)]
pub struct Done {
    owner: Arc<dyn Completion>,
    serial: u64,
}

impl Done {
    pub fn new(owner: Arc<dyn Completion>, serial: u64) -> Self {
        Self { owner, serial }
    }
    pub fn wait(&self) -> Result<(), Error> {
        self.owner.wait(self.serial)
    }

    pub fn is_done(&self) -> bool {
        self.owner.is_done(self.serial)
    }

    pub fn sent(&self) -> Result<(), Error> {
        self.owner.sent(self.serial)
    }

    pub(crate) fn is_composed(&self) -> bool {
        self.owner.is_composed()
    }

    pub fn look(&self) -> Option<std::time::Duration> {
        self.owner.look()
    }

    /// Both proofs as one: `earlier`'s submission first, then this one's.
    pub fn after(self, earlier: Done) -> Done {
        Done::new(Arc::new(Both(earlier, self)), 0)
    }
}

/// Two submissions' proofs: done when both are, waited for in their order.
struct Both(Done, Done);

impl Completion for Both {
    fn wait(&self, _: u64) -> Result<(), Error> {
        self.0.wait()?;
        self.1.wait()
    }

    fn is_done(&self, _: u64) -> bool {
        self.0.is_done() && self.1.is_done()
    }

    fn sent(&self, _: u64) -> Result<(), Error> {
        self.0.sent()?;
        self.1.sent()
    }

    fn is_composed(&self) -> bool {
        true
    }

    fn look(&self) -> Option<std::time::Duration> {
        self.1.look().or_else(|| self.0.look())
    }
}
