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
}
