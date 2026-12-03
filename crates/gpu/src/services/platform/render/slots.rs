//! Structural bound: one spare/pending owner beside the active slot, never both.
use super::retirement::{Retained, Retention};
use crate::constants::overlap as words;
use crate::model::Error;

pub(super) struct Slots<T> {
    spare: Option<Retained<T>>,
    sent: Option<Retained<T>>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self {
            spare: None,
            sent: None,
        }
    }
}

impl<T> Slots<T> {
    #[cfg(test)]
    pub fn other(&self) -> Option<&T> {
        self.spare.as_deref().or(self.sent.as_deref())
    }

    pub fn prepare(
        &mut self,
        retention: &Retention,
        make: impl FnOnce() -> Result<T, Error>,
    ) -> Result<(), Error> {
        retention.check()?;
        if self.spare.is_none() && self.sent.is_none() {
            self.spare = Some(Retained::new(make()?, retention));
        }
        Ok(())
    }

    pub fn retire(
        &mut self,
        retention: &Retention,
        retire: impl FnOnce(&mut T) -> Result<(), Error>,
    ) -> Result<(), Error> {
        retention.check()?;
        if let Some(sent) = &mut self.sent {
            if let Err(error) = retire(sent) {
                retention.quarantine();
                return Err(error);
            }
            self.spare = self.sent.take();
        }
        Ok(())
    }

    /// Exchange only with positively retired storage. The active owner remains external.
    pub fn exchange(
        &mut self,
        retention: &Retention,
        swap: impl FnOnce(&mut T),
    ) -> Result<(), Error> {
        retention.check()?;
        let Some(mut spare) = self.spare.take() else {
            retention.quarantine();
            return Err(Error::Driver(words::BUSY.into()));
        };
        swap(&mut spare);
        self.sent = Some(spare);
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/overlap_slots.rs"]
mod tests;
