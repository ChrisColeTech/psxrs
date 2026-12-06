//! The sampling thread: finds the chosen guest threads, samples them each tick, and writes the
//! rows and the run's totals.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::exports::Exports;
use super::identify::{self, Slots};
use super::marks;
use super::modules::{Loaded, Modules};
use super::symbols::Symbols;
use super::tally::{Key, Names, Tally};
use crate::cli::lift_run::lift_protocol::trace;
use crate::constants::sample as words;
use crate::services::platform::{ProcessMemory, SampledThread, Ticker, modules_of, threads_of};

/// The guest process and the guest threads to sample in it.
pub(crate) struct Guest {
    pub pid: u32,
    pub memory: ProcessMemory,
    pub wanted: Vec<u64>,
}

/// The threads being sampled and their counts, by guest thread id.
#[derive(Default)]
pub(crate) struct Sampling {
    targets: Vec<(u64, SampledThread)>,
    rows: BTreeMap<u64, Tally>,
    totals: BTreeMap<u64, Tally>,
}

impl Sampling {
    pub(crate) fn watch(&mut self, guest: u64, thread: SampledThread) {
        self.targets.push((guest, thread));
    }

    pub(crate) fn watching(&self, guest: u64) -> bool {
        self.targets.iter().any(|(id, _)| *id == guest)
    }

    /// One sample of each thread; a thread that can't be read any more (it ended) is dropped.
    pub(crate) fn take(&mut self, symbols: &Symbols, modules: &Modules) {
        let (rows, totals) = (&mut self.rows, &mut self.totals);
        self.targets.retain(|(guest, thread)| {
            let Ok(rip) = thread.rip() else {
                trace::write(&format!("lift sample: guest thread {guest} ended\n"));
                return false;
            };
            let place = symbols.place(rip);
            let key = Key::of(marks::current(*guest), place, modules.place(rip));
            rows.entry(*guest).or_default().add(key);
            totals.entry(*guest).or_default().add(key);
            true
        });
    }

    /// The row's lines, one per thread, and a new row.
    pub(crate) fn row_lines(&mut self, names: &Names<'_>) -> Vec<String> {
        let rows = std::mem::take(&mut self.rows);
        rows.iter()
            .map(|(&id, tally)| tally.line(id, words::TOP, names))
            .collect()
    }

    pub(crate) fn totals(&self) -> &BTreeMap<u64, Tally> {
        &self.totals
    }
}

/// The thread's body: samples until `stop` is set.
pub(crate) fn sample(guest: Guest, symbols: Symbols, imports: Vec<String>, stop: Arc<AtomicBool>) {
    let mut modules = Modules::default();
    let read_modules = |modules: &mut Modules| match modules_of(guest.pid) {
        Ok(loaded) => {
            let loaded = loaded.into_iter().map(|it| Loaded {
                base: it.base,
                bytes: it.bytes,
                name: it.name,
                path: it.path,
            });
            let read = |path: &str| Exports::read(&std::fs::read(path).unwrap_or_default());
            modules.update(loaded, read);
        }
        Err(error) => trace::write(&format!("lift sample: {error}\n")),
    };
    read_modules(&mut modules);
    let ticker = match Ticker::every(words::TICK_MICROS) {
        Ok(ticker) => ticker,
        Err(error) => return trace::write(&format!("lift sample: no timer: {error}\n")),
    };
    trace::write(&format!(
        "lift sample: threads {:?} every {} us, {} image functions\n",
        guest.wanted,
        words::TICK_MICROS,
        symbols.len()
    ));
    let mut sampling = Sampling::default();
    let (begin, mut tick, mut row_from) = (Instant::now(), 0u64, 0u64);
    let mut last_error = String::new();
    while !stop.load(Ordering::Relaxed) {
        ticker.wait();
        let missing = guest.wanted.iter().any(|&id| !sampling.watching(id));
        let found =
            (missing && tick % words::RESCAN_TICKS == 0).then(|| find(&guest, &mut sampling));
        if let Some(Err(error)) = found
            && error != last_error
        {
            trace::write(&format!("lift sample: {error}\n"));
            last_error = error;
        }
        sampling.take(&symbols, &modules);
        tick += 1;
        let now = begin.elapsed().as_millis() as u64;
        if now - row_from >= words::ROW_MS {
            let names = Names {
                symbols: &symbols,
                imports: &imports,
                modules: &modules,
            };
            for line in sampling.row_lines(&names) {
                let length = now - row_from;
                trace::write(&format!("lift sample {now} ms: {length} ms, {line}\n"));
            }
            row_from = now;
            read_modules(&mut modules);
        }
    }
    let now = begin.elapsed().as_millis() as u64;
    let names = Names {
        symbols: &symbols,
        imports: &imports,
        modules: &modules,
    };
    for (&id, tally) in sampling.totals() {
        let line = tally.line(id, words::TOP, &names);
        trace::write(&format!(
            "lift sample total {now} ms: {tick} ticks, {line}\n"
        ));
    }
}

/// Looks for the wanted threads that aren't sampled yet.
fn find(guest: &Guest, sampling: &mut Sampling) -> Result<(), String> {
    let mut slots = Vec::new();
    for thread in threads_of(guest.pid)? {
        let mut bytes = [0u8; words::TLS_SLOTS * 8];
        if guest
            .memory
            .read(thread.teb + words::TEB_TLS_SLOTS, &mut bytes)
            .is_err()
        {
            continue;
        }
        let values = bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|w| u64::from_le_bytes(*w))
            .collect();
        slots.push(Slots {
            os_id: thread.id,
            values,
        });
    }
    let ids = identify::guest_ids(&slots, |at| {
        let mut context = [0u8; words::CONTEXT_BYTES];
        guest.memory.read(at, &mut context).ok()?;
        Some((word(&context[..8]), word(&context[8..])))
    })?;
    for &id in &guest.wanted {
        let Some(&os_id) = ids.get(&id).filter(|_| !sampling.watching(id)) else {
            continue;
        };
        sampling.watch(id, SampledThread::open(os_id)?);
        trace::write(&format!(
            "lift sample: guest thread {id} is OS thread {os_id}\n"
        ));
    }
    Ok(())
}

fn word(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes.try_into().unwrap_or([0; 8]))
}

#[cfg(test)]
#[path = "../../tests/sampler_run.rs"]
mod tests;
