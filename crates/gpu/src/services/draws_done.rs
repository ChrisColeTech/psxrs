//! What waits for the draws a renderer sent and hasn't finished (`executor::Renderer::send`).

use crate::model::Error;

/// The draws a renderer sent and hasn't finished.
pub trait DrawsDone: Send + Sync {
    /// Whether none is left running.
    fn idle(&self) -> bool;

    /// Returns when every one is done.
    fn wait(&self) -> Result<(), Error>;
}
