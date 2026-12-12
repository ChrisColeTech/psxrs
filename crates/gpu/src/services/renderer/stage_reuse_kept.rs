//! Whether a stage's last load still holds (`stage_reuse.rs`), and the guest memory that notes
//! what a load reads.

use std::sync::{Arc, Mutex, PoisonError};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError, sections::GuestSections};

use super::super::super::modules::Modules;
use super::{Held, Inputs, Read};
use crate::model::Error;
use crate::services::watch_check;

/// Whether `held` is this draw's stage: the same inputs, the same kept program and fetch
/// shader, and every byte its load read unchanged. Bytes that compared equal get the new
/// look's stamp, as `sources.rs` does.
pub(super) fn kept(
    held: &mut Held,
    inputs: &Inputs,
    modules: &mut Modules,
    memory: &dyn GuestAccess,
) -> Result<bool, Error> {
    if held.inputs != *inputs {
        return Ok(false);
    }
    if !Arc::ptr_eq(&modules.program(inputs.address, memory)?, &held.program) {
        return Ok(false);
    }
    if let Some((address, fetch)) = &held.fetch
        && !Arc::ptr_eq(&modules.fetch(*address, memory)?, fetch)
    {
        return Ok(false);
    }
    Ok(unchanged(&mut held.reads, memory))
}

/// Whether every read holds the same bytes: by the write watch, one call for all of them, where
/// it says unchanged since the read's stamp and the run isn't checking; otherwise by reading
/// and comparing.
fn unchanged(reads: &mut [Read], memory: &dyn GuestAccess) -> bool {
    if reads.is_empty() {
        return true;
    }
    let looks: Vec<_> = reads
        .iter()
        .map(|(address, bytes, since)| (*address, bytes.len() as u64, *since))
        .collect();
    let answers = memory.watch_many(&looks);
    let checking = watch_check::checking();
    let mut now = Vec::new();
    for ((address, bytes, stamp), answer) in reads.iter_mut().zip(answers) {
        if watch_check::skips(&answer, stamp.is_some(), checking) {
            continue;
        }
        now.clear();
        now.resize(bytes.len(), 0);
        if memory.read(*address, &mut now).is_err() || now != *bytes {
            return false;
        }
        *stamp = answer.stamp;
    }
    true
}

/// Guest memory that notes each read, with the bytes it gave.
pub(super) struct Noting<'a> {
    pub memory: &'a dyn GuestAccess,
    pub reads: Mutex<Vec<Read>>,
}

impl GuestAccess for Noting<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.memory.read(address, bytes)?;
        let mut reads = self.reads.lock().unwrap_or_else(PoisonError::into_inner);
        let same = |(at, held, _): &Read| *at == address && **held == *bytes;
        if !reads.iter().any(same) {
            reads.push((address, bytes.to_vec(), None));
        }
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.memory.write(address, bytes)
    }

    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        self.memory.watch(address, length, since)
    }

    fn watch_many(&self, looks: &[(u64, u64, Option<Stamp>)]) -> Vec<Watched> {
        self.memory.watch_many(looks)
    }

    fn written_since(&self, address: u64, length: u64, since: Stamp) -> Option<Vec<(u64, u64)>> {
        self.memory.written_since(address, length, since)
    }

    fn sections(&self) -> Option<&dyn GuestSections> {
        self.memory.sections()
    }

    fn sections_for(&self, address: u64, length: u64) -> Option<&dyn GuestSections> {
        self.memory.sections_for(address, length)
    }
}
