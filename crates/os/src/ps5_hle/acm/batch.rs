//! Batches: the job records kept by batch buffer and offset, `BatchStartBuffers` running a
//! buffer's jobs in order, and `BatchWait` on a batch, which has finished by then.
//!
//! The start's second argument: GTA VI's two calls (`0x14078a3dd`, `0x142737926`) pass 0 with
//! one batch info in the list, and AnyPS5 reads no count; so psxrs takes the list's first info
//! for 0 and stops by name on any other value. A non-null batch error is refused (AnyPS5: the
//! firmware does). Batch ids count from 1 across the library; a wait on any id it gave out is
//! done (every batch finished when it started), and a wait on another stops by name.

use super::run::{self, Job};
use super::{Acm, BAD_CONTEXT, BAD_POINTER, arg, guest};
use crate::{Args, RegistryError};

impl Acm {
    /// Keeps `job`, whose first record is at `offset` of `buffer`. A record written at or
    /// before a kept one means the title is building the buffer again: those jobs go.
    pub(super) fn keep(&self, buffer: u64, offset: u64, job: Job) -> Result<(), RegistryError> {
        let mut state = self.lock("sceAcm job")?;
        let jobs = state.pending.entry(buffer).or_default();
        jobs.split_off(&offset);
        jobs.insert(offset, job);
        Ok(())
    }

    /// `BatchStartBuffers(context, 0, infos[], *error, *batch)`.
    pub(super) fn start_buffers(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAcmBatchStartBuffers";
        let (context, second, infos, error, out) = (
            arg(args, 0) as u32,
            arg(args, 1),
            arg(args, 2),
            arg(args, 3),
            arg(args, 4),
        );
        if infos == 0 || out == 0 || error != 0 {
            return Ok(BAD_POINTER);
        }
        let mut state = self.lock(NAME)?;
        if !state.contexts.contains(&context) {
            return Ok(BAD_CONTEXT);
        }
        if second != 0 {
            let detail = format!("second argument {second}: only 0 (one batch info) is known");
            return Err(RegistryError::new("Unimplemented", NAME, detail));
        }
        let info = guest::pointer(args, infos, 0).and_then(|at| guest::info(args, at));
        let Some(info) = info else {
            return Ok(BAD_POINTER);
        };
        let id = state.next_batch.wrapping_add(1).max(1);
        if args.write_memory(out, &id.to_le_bytes()).is_err() {
            return Ok(BAD_POINTER);
        }
        state.next_batch = id;
        let mut now = state.pending.remove(&info.buffer).unwrap_or_default();
        let later = now.split_off(&info.offset);
        if !later.is_empty() {
            state.pending.insert(info.buffer, later);
        }
        for job in now.values() {
            run::run(args, &mut state.dsp, job)?;
        }
        Ok(0)
    }

    /// `BatchWait(context, batch, timeout)`: the batch finished when it started.
    pub(super) fn batch_wait(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAcmBatchWait";
        let (context, batch) = (arg(args, 0) as u32, arg(args, 1) as u32);
        let state = self.lock(NAME)?;
        if !state.contexts.contains(&context) {
            return Ok(BAD_CONTEXT);
        }
        if batch == 0 || batch > state.next_batch {
            let detail = format!("batch {batch} was never started");
            return Err(RegistryError::new("Unimplemented", NAME, detail));
        }
        Ok(0)
    }
}
