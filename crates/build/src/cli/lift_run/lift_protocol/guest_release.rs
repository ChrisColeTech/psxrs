//! A checked host store, never permission for the device to write an imported buffer.
//! Mapping requests take the gate after GPU settle and through their protection updates.
//! Outstanding words hold only a ticket, not the gate. A revoke removes the ticket even
//! when a later request restores the identical protection and section.

use std::sync::{Arc, Mutex, MutexGuard, Weak};

use os::sections::{GuestSection, ReleaseWord};
use os::{Protections, RegistryError};

use super::{Access, inside, refused};
use crate::constants::guest::MAP_PAGE;
use crate::constants::track::CHECKED_RELEASE;

#[derive(Default)]
pub(in super::super) struct Releases(Mutex<Tickets>);

#[derive(Default)]
pub(in super::super) struct Tickets(Vec<(u64, Weak<()>)>);

pub(super) fn enabled() -> Option<Releases> {
    std::env::var(CHECKED_RELEASE)
        .is_ok_and(|v| v == "1")
        .then(Releases::default)
}

impl Tickets {
    pub(in super::super) fn revoke(&mut self, at: u64, size: u64) {
        let start = at - at % MAP_PAGE;
        let end = at
            .saturating_add(size)
            .checked_next_multiple_of(MAP_PAGE)
            .unwrap_or(u64::MAX);
        self.0
            .retain(|(word, ticket)| ticket.strong_count() != 0 && (*word < start || *word >= end));
    }
}

impl Releases {
    fn lock(&self) -> Result<MutexGuard<'_, Tickets>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new("guest memory", "release", "gate failed"))
    }

    fn prepare<'a>(
        &'a self,
        at: u64,
        rights: &'a Protections,
        lookup: impl Fn() -> Option<GuestSection> + 'a,
        publish: impl FnOnce(GuestSection, u32) -> Result<(), RegistryError> + 'a,
    ) -> Result<ReleaseWord<'a>, RegistryError> {
        inside("release", at, 4)?;
        let deny = move |reason| refused("release", at, 4, reason);
        let validate = move || {
            let writable = rights.region(at)?.is_some_and(|(_, end, protection)| {
                at + 4 <= end && Protections::access(protection) & Protections::WRITE != 0
            });
            if !at.is_multiple_of(4) || !writable {
                return Err(deny("no aligned writable word"));
            }
            lookup()
                .filter(|view| {
                    view.address <= at
                        && view
                            .address
                            .checked_add(view.size)
                            .is_some_and(|end| at + 4 <= end)
                })
                .ok_or_else(|| deny("no live section"))
        };
        let mut tickets = self.lock()?;
        let expected = validate()?;
        let ticket = Arc::new(());
        tickets.0.retain(|(_, old)| old.strong_count() != 0);
        tickets.0.push((at, Arc::downgrade(&ticket)));
        drop(tickets);
        Ok(Box::new(move |word| {
            let mut held = self.lock()?;
            let index = held
                .0
                .iter()
                .position(|(_, t)| t.ptr_eq(&Arc::downgrade(&ticket)))
                .ok_or_else(|| deny("mapping or protection revoked"))?;
            held.0.swap_remove(index);
            if validate()? != expected {
                return Err(deny("section replaced"));
            }
            publish(expected, word)
        }))
    }
}

impl Access {
    #[cfg(windows)]
    pub(super) fn observe_release(&self, at: u64) -> &'static str {
        let Some(view) = self.views.as_ref().filter(|view| view.active()) else {
            return "private";
        };
        if !at.is_multiple_of(4) || inside("release", at, 4).is_err() {
            return "address";
        }
        match self.protections.word_snapshot(at) {
            "writable" => view.release_snapshot(at),
            reason => reason,
        }
    }

    pub(in super::super) fn changing(
        &self,
        range: Option<(u64, u64)>,
    ) -> Result<Option<MutexGuard<'_, Tickets>>, RegistryError> {
        let mut gate = self.releases.as_ref().map(Releases::lock).transpose()?;
        if let (Some(held), Some((at, size))) = (gate.as_mut(), range) {
            held.revoke(at, size);
        }
        Ok(gate)
    }

    pub(super) fn prepare_release(
        &self,
        at: u64,
    ) -> Result<Option<ReleaseWord<'_>>, RegistryError> {
        let Some(gate) = &self.releases else {
            return Ok(None);
        };
        let Some(view) = self.mirror() else {
            return Ok(None);
        };
        let lookup = move || view.section_at(at);
        let publish = move |expected, word| {
            // Like a device store, the mirror cannot fault on the runner's armed pages.
            // Bracket the store so even a concurrent look cannot miss the change.
            self.watch
                .changing_range((at, 4), || view.publish(at, expected, word))
                .map_err(|reason| refused("release", at, 4, &reason))
        };
        gate.prepare(at, &self.protections, lookup, publish)
            .map(Some)
    }
}

#[cfg(test)]
#[path = "tests/guest_release.rs"]
mod tests;
