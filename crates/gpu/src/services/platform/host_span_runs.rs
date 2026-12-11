//! Which live sections hold a range of guest memory, and where they are in this process
//! (`host_spans.rs`). A range may cross from one section into the next: a title maps a pool
//! in several calls and describes one buffer over all of it (First Light's 542 MiB V# over a
//! 512 MiB mapping and the one after it, docs/waves/FLWIN.md A1). Such a run is one span only
//! when its views are neighbours here too, which the window gives (`guest_import_views.rs`).

use os::sections::{GuestSection, GuestSections};

use super::super::guest_import_calls::{Window, map_view};
use super::HostSpans;
use crate::model::Error;

/// The live sections as of a generation, and how many times a newer list no longer held
/// memory an older one did: an import made before that count moved may be of memory gone.
pub(super) struct Live {
    generation: u64,
    list: Vec<GuestSection>,
    removals: u64,
}

/// Whether a section of `list` holds all of `old` (runs grow and join; a view of the same
/// serial is the same mapping).
fn covered(old: &GuestSection, list: &[GuestSection]) -> bool {
    list.iter().any(|new| {
        new.serial == old.serial
            && new.address <= old.address
            && old.address + old.size <= new.address + new.size
    })
}

/// Live sections that together hold a range: the one its first byte is in, then each one
/// that starts where the one before ends (none when the first holds all of it).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Run {
    pub first: GuestSection,
    pub rest: Vec<GuestSection>,
}

impl Run {
    /// The guest address after the run's last byte.
    pub fn end(&self) -> u64 {
        let last = self.rest.last().unwrap_or(&self.first);
        last.address + last.size
    }
}

/// The run of `list` that holds `[address, end)`, or `None` when some byte of it is in no
/// section.
pub(super) fn run(list: &[GuestSection], address: u64, end: u64) -> Option<Run> {
    let whole = |section: &&GuestSection| {
        section.address <= address && end <= section.address + section.size
    };
    if let Some(first) = list.iter().find(whole) {
        let rest = Vec::new();
        return Some(Run {
            first: *first,
            rest,
        });
    }
    let starts = |section: &&GuestSection| {
        section.address <= address && address < section.address + section.size
    };
    let first = *list.iter().find(starts)?;
    let (mut rest, mut reached) = (Vec::new(), first.address + first.size);
    while reached < end {
        let next = list
            .iter()
            .find(|it| it.address == reached && it.size > 0)?;
        reached += next.size;
        rest.push(*next);
    }
    Some(Run { first, rest })
}

impl HostSpans {
    /// What `find` makes of the live sections. They are asked again only when their
    /// generation moved or the ones kept give nothing: asking walks the host's regions, a
    /// kernel call each (macOS `mach_vm_region`), and was 41% of First Light's GPU thread at
    /// one per bound buffer (M7.md §26.7). Memory the runner commits itself (a thread's stack)
    /// moves no generation, so a miss asks again before it is a miss.
    /// Also answers how many times memory was taken away so far (`Live::removals`).
    pub(super) fn found<T>(
        &self,
        sections: &dyn GuestSections,
        find: impl Fn(&[GuestSection]) -> Option<T>,
    ) -> Result<Option<(T, u64)>, Error> {
        let mut live = self
            .live
            .lock()
            .map_err(|_| Error::Driver("the live sections' lock is poisoned".into()))?;
        let generation = sections.generation();
        if let Some(kept) = &*live
            && kept.generation == generation
            && let Some(found) = find(&kept.list)
        {
            return Ok(Some((found, kept.removals)));
        }
        let list = sections.live();
        let found = find(&list);
        let removals = live.as_ref().map_or(0, |kept| {
            kept.removals + u64::from(kept.list.iter().any(|old| !covered(old, &list)))
        });
        *live = Some(Live {
            generation,
            list,
            removals,
        });
        Ok(found.map(|found| (found, removals)))
    }

    /// The live section that `holds`.
    #[cfg(test)]
    pub(super) fn holding(
        &self,
        sections: &dyn GuestSections,
        holds: impl Fn(&GuestSection) -> bool,
    ) -> Result<Option<(GuestSection, u64)>, Error> {
        self.found(sections, |list| list.iter().find(|it| holds(it)).copied())
    }

    /// Where the run's first byte is in this process, or `None` when its views are not one
    /// after the other here (a view mapped outside the window).
    pub(super) fn run_view(
        &self,
        sections: &dyn GuestSections,
        run: &Run,
    ) -> Result<Option<usize>, Error> {
        let first = self.view(sections, &run.first)?;
        let mut next = first as u64 + run.first.size;
        for section in &run.rest {
            if self.view(sections, section)? as u64 != next {
                return Ok(None);
            }
            next += section.size;
        }
        Ok(Some(first))
    }

    fn view(&self, sections: &dyn GuestSections, section: &GuestSection) -> Result<usize, Error> {
        let mut mapped = self
            .mapped
            .lock()
            .map_err(|_| Error::Driver("the guest mappings' lock is poisoned".into()))?;
        let key = (section.address, section.serial);
        if let Some(view) = mapped.get(&key) {
            return Ok(*view);
        }
        let window = self.window.get_or_init(Window::reserve);
        let handle = sections.open(section).map_err(Error::Driver)?;
        let view = map_view(handle, section, window.as_ref()).map_err(Error::Driver)?;
        mapped.insert(key, view);
        Ok(view)
    }
}

#[cfg(test)]
#[path = "tests/host_span_runs.rs"]
mod tests;
