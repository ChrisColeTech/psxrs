//! Batches: the title's batch buffer and its info block, the job records appended there, and
//! the batch ids `BatchStart` gives and `BatchWait` takes back. psxrs keeps each record's job
//! on the host, by the batch buffer's address, and runs a buffer's jobs in order when it
//! starts; every job has finished, its results written, when `BatchStart` returns.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/mod.rs` (the info block: buffer, offset +8,
//! size +0x10, last good job +0x18, its return address +0x20; JOB_CREATION when a record does
//! not fit; the 32-byte batch error; INVALID_BATCH for an unknown or waited batch).

use std::collections::HashMap;

use super::jobs::Job;
use super::{Ajm, INVALID_BATCH, INVALID_CONTEXT, INVALID_PARAMETER, JOB_CREATION, arg};
use crate::{Args, RegistryError};

const INFO_BYTES: usize = 40;
const OFFSET: u64 = 8;
const SIZE: u64 = 0x10;
const LAST_GOOD_JOB: u64 = 0x18;
const ERROR_BYTES: usize = 32;

#[derive(Default)]
pub(super) struct Batches {
    /// Jobs not yet run, by batch buffer.
    pending: HashMap<u64, Vec<Job>>,
    /// (context, batch) started and not yet waited for.
    started: Vec<(u32, u32)>,
    next: u32,
}

fn read_u64(args: &dyn Args, address: u64) -> Option<u64> {
    let mut bytes = [0; 8];
    args.read_memory(address, &mut bytes).ok()?;
    Some(u64::from_le_bytes(bytes))
}

impl Ajm {
    /// Appends a record of `size` bytes to the batch `info` describes and keeps `job` for it;
    /// the code is JOB_CREATION when the info cannot be read or the record does not fit.
    pub(super) fn append(
        &self,
        args: &dyn Args,
        info: u64,
        size: u64,
        job: Job,
    ) -> Result<u64, RegistryError> {
        let fields = (
            read_u64(args, info),
            read_u64(args, info + OFFSET),
            read_u64(args, info + SIZE),
        );
        let (Some(buffer), Some(offset), Some(limit)) = fields else {
            return Ok(JOB_CREATION);
        };
        let Some(end) = offset.checked_add(size).filter(|end| *end <= limit) else {
            return Ok(JOB_CREATION);
        };
        let record = buffer + offset;
        let mut written = args.write_memory(record, &vec![0; size as usize]).is_ok();
        written &= args.write_memory(info + OFFSET, &end.to_le_bytes()).is_ok();
        let last = [record.to_le_bytes(), [0; 8]].concat();
        written &= args.write_memory(info + LAST_GOOD_JOB, &last).is_ok();
        if !written {
            return Ok(JOB_CREATION);
        }
        let mut state = self.lock("sceAjmBatchJob")?;
        state.batches.pending.entry(buffer).or_default().push(job);
        Ok(0)
    }

    /// `BatchInitialize(buffer, size, *info)`: an empty batch; jobs kept for the buffer go.
    pub(super) fn batch_initialize(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (buffer, size, info) = (arg(args, 0), arg(args, 1), arg(args, 2));
        if buffer == 0 || info == 0 {
            return Ok(INVALID_PARAMETER);
        }
        let mut block = [0; INFO_BYTES];
        block[..8].copy_from_slice(&buffer.to_le_bytes());
        block[SIZE as usize..SIZE as usize + 8].copy_from_slice(&size.to_le_bytes());
        if args.write_memory(info, &block).is_err() {
            return Ok(INVALID_PARAMETER);
        }
        self.lock("sceAjmBatchInitialize")?
            .batches
            .pending
            .remove(&buffer);
        Ok(0)
    }

    /// `BatchStart(context, info, priority, *error, *batch)`: runs the batch's jobs in order.
    pub(super) fn batch_start(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAjmBatchStart";
        let (context, info, error, out) = (
            arg(args, 0) as u32,
            arg(args, 1),
            arg(args, 3),
            arg(args, 4),
        );
        let mut state = self.lock(NAME)?;
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        let Some(buffer) = (info != 0 && out != 0)
            .then(|| read_u64(args, info))
            .flatten()
        else {
            return Ok(INVALID_PARAMETER);
        };
        let id = state.batches.next.wrapping_add(1).max(1);
        if args.write_memory(out, &id.to_le_bytes()).is_err() {
            return Ok(INVALID_PARAMETER);
        }
        if error != 0 && args.write_memory(error, &[0; ERROR_BYTES]).is_err() {
            return Ok(INVALID_PARAMETER);
        }
        let jobs = state.batches.pending.remove(&buffer).unwrap_or_default();
        for job in &jobs {
            super::run::run(&mut state.instances, args, job)?;
        }
        state.batches.next = id;
        state.batches.started.push((context, id));
        Ok(0)
    }

    /// `BatchWait(context, batch, timeout, *error)`: the batch has finished; waiting ends it.
    pub(super) fn batch_wait(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (context, batch, error) = (arg(args, 0) as u32, arg(args, 1) as u32, arg(args, 3));
        let mut state = self.lock("sceAjmBatchWait")?;
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        let started = &mut state.batches.started;
        let Some(index) = started.iter().position(|kept| *kept == (context, batch)) else {
            return Ok(INVALID_BATCH);
        };
        started.remove(index);
        if error != 0 && args.write_memory(error, &[0; ERROR_BYTES]).is_err() {
            return Ok(INVALID_PARAMETER);
        }
        Ok(0)
    }
}
