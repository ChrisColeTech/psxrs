//! The gfx7 compute programs seen so far, each by a number (FLWIN-SPEED C5). A dispatch's key
//! held the program's whole code, which every dispatch copied three or four times and hashed
//! with SipHash in each of the lane path's, the wave model's and the write plans' maps (a
//! dispatch cost about 40 µs of the command thread at First Light's pier). Now the code is
//! hashed once a dispatch, copied only the first time it is seen, and the maps key by its
//! number. Two codes have one number exactly when their bytes are equal.
//!
//! A dispatch's program is kept by its address with every byte it was read from
//! (`sources.rs`, as draws keep theirs; FLWIN-DRAW D2): a use the write watch calls unchanged,
//! or whose bytes all compare equal, is the kept program and its number, with no load, no scan
//! and no hash of its code.

use std::sync::Arc;

use os::GuestAccess;

use super::sources::{Kind, Sources};
use crate::constants::KEPT_PROGRAMS;
use crate::model::Error;
use crate::services::kept::KeyMap;
use crate::services::programs::{self, GuestProgram};

pub(super) struct Codes {
    numbers: KeyMap<Vec<u8>, u32>,
    programs: Sources<GuestProgram>,
    /// Each kept program's number, by the program's place: the program is held here, so its
    /// place names only it while it is.
    numbered: KeyMap<usize, (Arc<GuestProgram>, u32)>,
}

impl Default for Codes {
    fn default() -> Self {
        Self {
            numbers: KeyMap::default(),
            programs: Sources::configured(KEPT_PROGRAMS, Kind::Compute),
            numbered: KeyMap::default(),
        }
    }
}

impl Codes {
    pub(super) fn source_trace(&mut self) -> super::source_close::Slot<'_> {
        self.programs.trace()
    }

    /// `code`'s number: the one it was given when first seen, else the next.
    pub fn number(&mut self, code: &[u8]) -> u32 {
        if let Some(number) = self.numbers.get(code) {
            return *number;
        }
        let number = self.numbers.len() as u32;
        self.numbers.insert(code.to_vec(), number);
        number
    }

    /// The program whose first instruction is at `address`, as guest memory holds it now, and
    /// its code's number.
    pub fn program(
        &mut self,
        address: u64,
        memory: &dyn GuestAccess,
    ) -> Result<(Arc<GuestProgram>, u32), Error> {
        let load = |memory: &dyn GuestAccess| programs::load(address, memory);
        let program = self.programs.get(address, memory, load)?;
        let place = Arc::as_ptr(&program) as usize;
        let held = self.numbered.get(&place);
        if let Some((_, number)) = held.filter(|(held, _)| Arc::ptr_eq(held, &program)) {
            crate::services::measured::reuse::program(true);
            return Ok((program, *number));
        }
        crate::services::measured::reuse::program(false);
        let number = self.number(&program.code);
        if self.numbered.len() >= KEPT_PROGRAMS {
            self.numbered.clear();
        }
        self.numbered.insert(place, (Arc::clone(&program), number));
        Ok((program, number))
    }
}

#[cfg(test)]
#[path = "tests/compute_codes.rs"]
mod tests;
