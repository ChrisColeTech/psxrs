//! Structural bound: the active slot plus at most `SLOTS - 1` others, each either spare or
//! sent. A sent slot is reused only once it is retired, oldest first; sending waits for the
//! oldest only when every slot is in flight (docs/waves/W3.md §3).
use std::collections::VecDeque;

use super::retirement::{Retained, Retention};
use crate::constants::overlap::{self as words, SLOTS};
use crate::model::Error;

pub(super) struct Slots<T> {
    spare: Vec<Retained<T>>,
    sent: VecDeque<Retained<T>>,
    /// Slots made besides the active one: never more than `SLOTS - 1`.
    made: usize,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self {
            spare: Vec::new(),
            sent: VecDeque::new(),
            made: 0,
        }
    }
}

impl<T> Slots<T> {
    /// Every slot but the recording one: the spares, then those sent.
    #[cfg(test)]
    pub fn others(&self) -> impl Iterator<Item = &T> {
        let spare = self.spare.iter().map(|it| &**it);
        spare.chain(self.sent.iter().map(|it| &**it))
    }

    /// How many slots are sent and not yet retired.
    #[cfg(test)]
    pub fn in_flight(&self) -> usize {
        self.sent.len()
    }

    /// Makes a spare slot when none is left and the bound allows one more.
    pub fn prepare(
        &mut self,
        retention: &Retention,
        make: impl FnOnce() -> Result<T, Error>,
    ) -> Result<(), Error> {
        retention.check()?;
        if self.spare.is_empty() && self.made + 1 < SLOTS {
            self.spare.push(Retained::new(make()?, retention));
            self.made += 1;
        }
        Ok(())
    }

    /// Retires the oldest sent slot, waiting for it as `retire` does: true when there was one.
    pub fn retire_oldest(
        &mut self,
        retention: &Retention,
        retire: impl FnOnce(&mut T) -> Result<(), Error>,
    ) -> Result<bool, Error> {
        retention.check()?;
        let Some(sent) = self.sent.front_mut() else {
            return Ok(false);
        };
        if let Err(error) = retire(sent) {
            retention.quarantine();
            return Err(error);
        }
        self.spare.extend(self.sent.pop_front());
        Ok(true)
    }

    /// Retires, oldest first, the sent slots that are `done` without waiting, and then the
    /// oldest one waiting when no spare is left: after it a spare exists if any slot was sent.
    pub fn retire(
        &mut self,
        retention: &Retention,
        done: impl Fn(&T) -> bool,
        mut retire: impl FnMut(&mut T) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.retire_done(retention, done, &mut retire)?;
        if self.spare.is_empty() {
            self.retire_oldest(retention, retire)?;
        }
        Ok(())
    }

    /// Retires, oldest first, the sent slots that are `done`; stops at the first that isn't,
    /// so a later slot is never reused before an earlier one.
    pub fn retire_done(
        &mut self,
        retention: &Retention,
        done: impl Fn(&T) -> bool,
        mut retire: impl FnMut(&mut T) -> Result<(), Error>,
    ) -> Result<(), Error> {
        while self.sent.front().is_some_and(|sent| done(sent)) {
            self.retire_oldest(retention, &mut retire)?;
        }
        Ok(())
    }

    /// Retires every sent slot, oldest first, waiting for each.
    pub fn retire_all(
        &mut self,
        retention: &Retention,
        mut retire: impl FnMut(&mut T) -> Result<(), Error>,
    ) -> Result<(), Error> {
        while self.retire_oldest(retention, &mut retire)? {}
        Ok(())
    }

    /// Exchange only with positively retired storage. The active owner remains external.
    pub fn exchange(
        &mut self,
        retention: &Retention,
        swap: impl FnOnce(&mut T),
    ) -> Result<(), Error> {
        retention.check()?;
        let Some(mut spare) = self.spare.pop() else {
            retention.quarantine();
            return Err(Error::Driver(words::BUSY.into()));
        };
        swap(&mut spare);
        self.sent.push_back(spare);
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/overlap_slots.rs"]
mod tests;
