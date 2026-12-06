//! The runs of a dispatch that reads guest memory by address (docs/waves/RDNA.md batch 12).
//! The module reads it through the guest map, which goes in as one more binding. The
//! dispatch's stores go to copies, so a run that wanted a granule not yet imported changed
//! nothing: the granules are imported and the dispatch runs again from the same copies, at
//! most `ROUNDS` times. Then, before anything is written back, every granule it read is
//! checked: one no view holds stops it (the console's GPU would fault), and so does one that
//! meets memory the dispatch stores to (a read that may see this dispatch's own store, which
//! here it can't) or memory the device holds newer than the guest (`Checked`'s rule).

use os::sections::GuestSections;
use shader::MemoryRange;
use shader::guest_map::{GRANULE_SHIFT, UNMAPPED, WANTED};

use super::program::refused;
use crate::model::Error;
use crate::model::gfx10::guest_map::GuestMap;
use crate::services::platform::{Binding, GuestImports, Kind};

/// Runs before a dispatch that still wants a granule is stopped.
const ROUNDS: usize = 4;
const GRANULE: u64 = 1 << GRANULE_SHIFT;

pub(crate) type Execute<'a> = dyn FnMut(&[Binding], &[Vec<u8>]) -> Result<Vec<Vec<u8>>, Error> + 'a;

pub(crate) struct Guest<'a> {
    pub imports: &'a mut GuestImports,
    pub sections: &'a dyn GuestSections,
    /// The guest map's binding.
    pub binding: u32,
    /// The memory the dispatch stores to.
    pub stored: Vec<MemoryRange>,
    /// Why a range must not be used (`Checked`'s rule).
    pub check: &'a dyn Fn(u64, u64) -> Result<(), String>,
}

impl Guest<'_> {
    /// `execute` with the map added, as often as it takes; the memories after, without it.
    pub fn run(
        &mut self,
        execute: &mut Execute<'_>,
        bindings: &[Binding],
        memories: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, Error> {
        for _ in 0..ROUNDS {
            self.imports.sync(self.sections);
            let map = self.imports.map_bytes()?;
            let mut with_map = bindings.to_vec();
            with_map.push(Binding {
                binding: self.binding,
                kind: Kind::Storage,
                memory: memories.len(),
                offset: 0,
                bytes: map.len() as u64,
            });
            let mut all = memories.to_vec();
            all.push(map);
            let mut after = execute(&with_map, &all)?;
            let map = after.pop().ok_or_else(|| refused("lost its guest map"))?;
            let status = GuestMap::status(&map);
            if status & UNMAPPED != 0 {
                return Err(refused(
                    "read guest memory no view holds (the GPU would fault)",
                ));
            }
            if status & WANTED == 0 {
                self.check_reads(&map)?;
                return Ok(after);
            }
            let wanted = self.imports.map.granules(&map, true);
            if let Some(granule) = self.imports.want(self.sections, &wanted)?.first() {
                let reason = format!("read guest memory at {granule:#x}, which no view holds");
                return Err(refused(&reason));
            }
        }
        Err(refused(&format!(
            "still wanted guest memory after {ROUNDS} runs"
        )))
    }

    /// Every run of granules the dispatch read, against its stores and `check`.
    fn check_reads(&self, map: &[u8]) -> Result<(), Error> {
        let mut runs: Vec<(u64, u64)> = Vec::new();
        for granule in self.imports.map.granules(map, false) {
            match runs.last_mut() {
                Some((_, end)) if *end == granule => *end += GRANULE,
                _ => runs.push((granule, granule + GRANULE)),
            }
        }
        for (start, end) in runs {
            let range = MemoryRange {
                address: start,
                bytes: end - start,
            };
            if self.stored.iter().any(|stored| stored.overlaps(range)) {
                let reason = format!("read {range} by address, which it also stores to");
                return Err(refused(&reason));
            }
            (self.check)(start, end - start)
                .map_err(|reason| refused(&format!("read {range} by address: {reason}")))?;
        }
        Ok(())
    }
}
