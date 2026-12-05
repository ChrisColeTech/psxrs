//! `sceAgcDriverSubmitDcb(description *)`: a graphics command buffer (its address, then its
//! size in words). It goes to the gfx10 queue (`AgcQueue`), never to the PS4's executor, which
//! skips every `NOP` and would drop this console's flips with no error. The buffer has run when
//! the call returns. If a packet cannot run, the call stops by name, and the queue's error says
//! which packet and what the rest of the buffer held.
//!
//! `sceAgcSuspendPoint()` waits for the submitted buffers and ends the frame, so the queue's
//! state starts again. Buffers run before their submit returns, so the only wait is for one
//! that another thread is submitting: the queue's lock. reference-matched: rps5e
//! `agc/driver.rs:189-194` and `agc/pm4/queue.rs:281` (it waits, and the frame boundary resets
//! the queue), AnyPS5 `PacketExecution.cpp` (`submission.suspend` resets the graphics state).
//!
//! `sceAgcDriverSubmitAcb(queue, description *)`: a compute buffer (`submit_compute`); an empty
//! one runs nothing; a queue outside `0x20..0x59` or no description stops by name (AnyPS5
//! `Submit/src/Acb.cpp` stops, rps5e `driver.rs:161-179` drops it). `sceAgcDriverAgrSubmitDcb`
//! stops by name: rps5e refuses it unless asynchronous graphics was set up, AnyPS5 always.
//!
//! With a dump folder set, some buffers (the first ones, unless told otherwise) and their
//! packet lists (`listing`) are saved there before they run. reference-matched for the
//! description: rps5e `agc/driver.rs:107-140`, AnyPS5 `Submit/src/Dcb.cpp:160-180`.

mod listing;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use super::queue::{AgcQueue, Display};
use super::{DRIVER, LIBRARY, refuse, value};
use crate::gnm_packets::read;
use crate::video_out::VideoOut;
use crate::{Args, CommandBuffer, Registry, RegistryError, Value};

const DCB: &str = "sceAgcDriverSubmitDcb";
const AGR: &str = "sceAgcDriverAgrSubmitDcb";
const ACB: &str = "sceAgcDriverSubmitAcb";
/// The compute queues' ids (AnyPS5 `SubmissionRing.hpp`, its `SubmissionQueueEnd`).
const COMPUTE_QUEUES: std::ops::Range<u32> = 0x20..0x59;
const SUSPEND: &str = "sceAgcSuspendPoint";
/// The folder some submitted buffers are written to. Their contents are the title's, so it
/// belongs under the ignored `target`.
const DUMP: &str = "PSXRS_AGC_DUMP";
/// More memory to save with each of them, which no packet names: `<address>:<bytes>` pairs in
/// hexadecimal, with commas between them.
const DUMP_MEMORY: &str = "PSXRS_AGC_DUMP_MEMORY";
/// The number of the first buffer to save (0 without it), for a stop that comes later.
const DUMP_FROM: &str = "PSXRS_AGC_DUMP_FROM";
/// The most one of those may ask for.
const DUMP_MEMORY_LIMIT: usize = 0x20_0000;
const DUMP_LIMIT: u32 = 8;
/// The most words a command buffer may have (its size has 20 bits in a jump packet).
const WORD_LIMIT: u32 = 0xf_ffff;

struct Submits {
    queue: Arc<dyn AgcQueue>,
    display: Display,
    count: AtomicU32,
}

/// Registers the PS5's submit calls over `queue`, which flips through `video`.
pub fn register_agc_submit(
    registry: &mut Registry,
    video: &VideoOut,
    queue: Arc<dyn AgcQueue>,
) -> Result<(), RegistryError> {
    let shown = Arc::new(Display(Arc::clone(&video.0)));
    queue.attach(shown, Arc::clone(&video.0.memory));
    let submits = Arc::new(Submits {
        queue,
        display: Display(Arc::clone(&video.0)),
        count: AtomicU32::new(0),
    });
    type Call = fn(&Submits, &dyn Args) -> Result<u64, RegistryError>;
    let calls: [(&str, &str, &str, usize, Call); 4] = [
        (DRIVER, "UglJIZjGssM", DCB, 1, Submits::graphics),
        (DRIVER, "gSRnr79F8tQ", ACB, 2, Submits::compute),
        (DRIVER, "AhGvpITrf4M", AGR, 1, |_, args| {
            let words = read(args, value(args, 0), 3)?;
            let detail = format!("the asynchronous graphics queue, description {words:x?}");
            Err(refuse(AGR, detail))
        }),
        (LIBRARY, "h9z6+0hEydk", SUSPEND, 0, |submits, _| {
            submits.queue.frame_done().map(|()| 0)
        }),
    ];
    for (library, nid, name, arity, call) in calls {
        let submits = Arc::clone(&submits);
        let function = Arc::new(move |args: &dyn Args| call(&submits, args).map(Value::Integer));
        registry.register_with_arity(library, nid, name, arity, function)?;
    }
    Ok(())
}

impl Submits {
    fn graphics(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let description = value(args, 0);
        if description == 0 {
            return Ok(super::INVALID_ARGUMENT);
        }
        let words = read(args, description, 3)?;
        let address = u64::from(words[0]) | u64::from(words[1]) << 32;
        let count = words[2];
        if address == 0 || address & 3 != 0 || !(1..=WORD_LIMIT).contains(&count) {
            return Err(refuse(DCB, format!("{count} words at {address:#x}")));
        }
        let submit = self.count.fetch_add(1, Ordering::Relaxed);
        if let Some(folder) = std::env::var_os(DUMP)
            && is_saved(submit, &std::env::var(DUMP_FROM).unwrap_or("0".into()))?
        {
            let folder = Path::new(&folder).join(format!("submit-{submit:04}"));
            let listing = listing::list(args, address, count)?;
            let wanted = std::env::var(DUMP_MEMORY).unwrap_or_default();
            let memory = memory(args, &wanted)?;
            save(&folder, &listing, &memory).map_err(|error| {
                let detail = format!("{}: {error}", folder.display());
                RegistryError::new(DCB, DUMP, detail)
            })?;
        }
        let bytes = count * 4;
        let memory = &*self.display.0.memory;
        self.queue
            .submit(CommandBuffer { address, bytes }, &self.display, memory)?;
        Ok(0)
    }

    /// `(queue, description *)`: an empty buffer (no address or no words) runs nothing.
    fn compute(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (queue, description) = (value(args, 0) as u32, value(args, 1));
        if !COMPUTE_QUEUES.contains(&queue) || description == 0 {
            let detail = format!("queue {queue:#x}, description at {description:#x}");
            return Err(refuse(ACB, detail));
        }
        let words = read(args, description, 3)?;
        let address = u64::from(words[0]) | u64::from(words[1]) << 32;
        let count = words[2];
        if address == 0 || count == 0 {
            return Ok(0);
        }
        if address & 3 != 0 || count > WORD_LIMIT {
            return Err(refuse(ACB, format!("{count} words at {address:#x}")));
        }
        let (bytes, memory) = (count * 4, &*self.display.0.memory);
        let buffer = CommandBuffer { address, bytes };
        self.queue
            .submit_compute(queue, buffer, &self.display, memory)?;
        Ok(0)
    }
}

/// Whether this buffer is one to save: `wanted` is what `DUMP_FROM` says.
fn is_saved(submit: u32, wanted: &str) -> Result<bool, RegistryError> {
    let first: u32 = wanted.parse().map_err(|_| {
        let detail = format!("{wanted:?} is not a number");
        RegistryError::new(DCB, DUMP_FROM, detail)
    })?;
    Ok(submit >= first && submit - first < DUMP_LIMIT)
}

type Memory = Vec<(u64, Result<Vec<u8>, RegistryError>)>;

/// The memory `DUMP_MEMORY` names. A range that can't be read has its error instead, so the
/// others are still saved and the run goes on.
fn memory(args: &dyn Args, wanted: &str) -> Result<Memory, RegistryError> {
    let pairs = wanted.split(',').filter(|pair| !pair.is_empty());
    pairs
        .map(|pair| {
            let bad = || RegistryError::new(DCB, DUMP_MEMORY, format!("{pair} is not a range"));
            let (address, bytes) = pair.split_once(':').ok_or_else(bad)?;
            let address = u64::from_str_radix(address, 16).map_err(|_| bad())?;
            let count = usize::from_str_radix(bytes, 16).map_err(|_| bad())?;
            if count > DUMP_MEMORY_LIMIT {
                return Err(bad());
            }
            let mut bytes = vec![0; count];
            let read = args.read_memory(address, &mut bytes);
            Ok((address, read.map(|()| bytes)))
        })
        .collect()
}

fn save(folder: &Path, listing: &listing::Listing, memory: &Memory) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for (address, read) in memory {
        let name = folder.join(format!("memory-{address:012x}"));
        match read {
            Ok(bytes) => std::fs::write(name.with_extension("bin"), bytes)?,
            Err(error) => std::fs::write(name.with_extension("unreadable"), error.to_string())?,
        }
    }
    std::fs::write(folder.join("packets.txt"), &listing.text)?;
    for (address, words) in &listing.memory {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        std::fs::write(folder.join(format!("{address:012x}.bin")), bytes)?;
    }
    Ok(())
}
