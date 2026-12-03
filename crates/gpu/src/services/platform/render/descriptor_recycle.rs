//! The slot's lifecycle, separate from pool selection/allocation.
use super::{Capacity, DescriptorArena, State};
use crate::constants::descriptors as words;
use crate::model::Error;
use std::sync::Arc;

impl DescriptorArena {
    pub fn needs_discard(&self) -> bool {
        self.state == State::Recording
    }

    pub fn submitted(&mut self) -> Result<(), Error> {
        self.check()?;
        self.state = State::Pending;
        Ok(())
    }

    /// The caller has a successful synchronous fence completion, not just a returned wait.
    pub fn completed(&mut self) -> Result<(), Error> {
        if self.state != State::Pending {
            return Err(Error::Driver(words::BUSY.into()));
        }
        self.state = State::Ready;
        Ok(())
    }

    /// No submission; the caller discarded its command recording before releasing draws.
    pub fn discarded(&mut self) -> Result<(), Error> {
        self.check()?;
        self.state = State::Ready;
        Ok(())
    }

    pub fn reset(&mut self) -> Result<(), Error> {
        if self.state != State::Ready || self.blocks.iter().any(|b| Arc::strong_count(&b.pool) != 1)
        {
            return Err(Error::Driver(words::BUSY.into()));
        }
        self.epoch = self
            .epoch
            .checked_add(1)
            .ok_or_else(|| Error::Driver(words::OVERFLOW.into()))?;
        // No allocation or live set can escape a partially failed reset.
        self.state = State::Poisoned;
        let mut retained = 0;
        self.blocks.retain(|block| {
            let keep = block.capacity == Capacity::NORMAL && retained < words::RETAINED;
            if keep {
                retained += 1;
            } else {
                self.counts.destroyed += 1;
            }
            keep
        });
        for block in &mut self.blocks {
            self.device.reset(block.pool.handle)?;
            self.counts.resets += 1;
            block.remaining = block.capacity;
        }
        self.state = State::Ready;
        Ok(())
    }
}

impl Drop for DescriptorArena {
    fn drop(&mut self) {
        if self.state == State::Pending {
            // Defense in depth: even an owner dropped outside RenderDevice cannot free pools
            // for an unconfirmed submission. Their device Arcs remain owned until process exit.
            std::mem::forget(std::mem::take(&mut self.blocks));
        }
    }
}
