//! A submission-specific proof. Waiting never resets or recycles its resource owners.
use crate::model::Error;
use std::sync::Arc;

pub trait Completion: Send + Sync {
    fn wait(&self, serial: u64) -> Result<(), Error>;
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
}
