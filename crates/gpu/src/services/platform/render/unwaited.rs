//! Commands that are sent and not waited for: a new target's fill (`zeros.rs`). Every
//! submission waits on the device for the one before it (`queue.rs`), so what is sent here
//! runs before any batch sent later; a wait here waited for every batch in flight.
//!
//! Each command buffer is used again once the device has finished with it. What a recording
//! touches must be held until its `Done` is done (`Target::pending`).

use std::collections::VecDeque;
use std::sync::Arc;

use ash::vk;

use crate::constants::overlap::UNWAITED;
use crate::model::Error;
use crate::services::completion::Done;
use crate::services::platform::context::Context;
use crate::services::platform::resources::Commands;

pub(in crate::services::platform::render) struct Unwaited {
    context: Arc<Context>,
    /// Sent and not known to be finished, oldest first.
    sent: VecDeque<Commands>,
    spare: Vec<Commands>,
    /// The last one sent: done once the device has finished everything sent here.
    latest: Option<Done>,
}

impl Unwaited {
    pub fn new(context: &Arc<Context>) -> Self {
        Self {
            context: Arc::clone(context),
            sent: VecDeque::new(),
            spare: Vec::new(),
            latest: None,
        }
    }

    /// Records with `record` and sends, waiting for nothing. The answer is done once the
    /// device has finished.
    pub fn run(&mut self, record: impl FnOnce(vk::CommandBuffer)) -> Result<Done, Error> {
        let mut commands = self.free()?;
        record(commands.begin()?);
        // A send that failed leaves its commands holding what the device may still use
        // (`commands.rs`): they are dropped, not used again.
        // Joined with the submissions reserved around it (`command_joined.rs`).
        let done = commands.send_ahead()?;
        self.sent.push_back(commands);
        self.latest = Some(done.clone());
        Ok(done)
    }

    /// Done once the device has finished everything sent so far; none when that is known.
    pub fn latest(&self) -> Option<Done> {
        self.latest.clone().filter(|it| !it.is_done())
    }

    /// Waits for everything sent.
    pub fn wait_all(&mut self) -> Result<(), Error> {
        while !self.sent.is_empty() {
            self.retire()?;
        }
        Ok(())
    }

    /// Commands nothing is using: spare ones, new ones, or, when as many as may be are in
    /// flight, the oldest of those once the device has finished with them.
    fn free(&mut self) -> Result<Commands, Error> {
        while self.sent.front().is_some_and(Commands::sent_done) {
            self.retire()?;
        }
        if self.spare.is_empty() && self.sent.len() >= UNWAITED {
            self.retire()?;
        }
        match self.spare.pop() {
            Some(commands) => Ok(commands),
            None => Commands::create(&self.context),
        }
    }

    fn retire(&mut self) -> Result<(), Error> {
        let Some(mut commands) = self.sent.pop_front() else {
            return Ok(());
        };
        commands.wait_sent()?;
        self.spare.push(commands);
        Ok(())
    }
}
