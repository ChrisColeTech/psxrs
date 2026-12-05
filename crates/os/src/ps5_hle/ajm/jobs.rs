//! The job forms GTA VI adds to its batches: initialize, clear context, decode, and decode
//! split. Each appends its record to the batch buffer and keeps the job's addresses; the
//! inputs are read and the outputs and results written when the batch runs.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/mod.rs` (the argument orders, the result pointer
//! of the decode forms as the seventh argument, a control record of 48 bytes, a run record of
//! 64, a split record of 32 and 16 for each buffer).

use super::{Ajm, INVALID_PARAMETER, arg};
use crate::{Args, RegistryError};

const CONTROL_RECORD: u64 = 48;
const RUN_RECORD: u64 = 64;
const SPLIT_RECORD: u64 = 32;
const BUFFER_RECORD: u64 = 16;
/// The most buffers a split job may name.
pub(super) const MOST_BUFFERS: u64 = 256;

/// A job's buffers: one (address, size), or a list of `count` 16-byte (address, size) pairs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Buffers {
    One { address: u64, size: u64 },
    List { address: u64, count: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Job {
    Initialize {
        instance: u32,
        params: u64,
        size: u64,
        result: u64,
    },
    Clear {
        instance: u32,
        result: u64,
    },
    Decode {
        instance: u32,
        input: Buffers,
        output: Buffers,
        result: u64,
    },
}

impl Ajm {
    /// `BatchJobInitialize(info, instance, *params, size, *result)`.
    pub(super) fn job_initialize(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let info = arg(args, 0);
        if info == 0 {
            return Ok(INVALID_PARAMETER);
        }
        let job = Job::Initialize {
            instance: arg(args, 1) as u32,
            params: arg(args, 2),
            size: arg(args, 3),
            result: arg(args, 4),
        };
        self.append(args, info, CONTROL_RECORD, job)
    }

    /// `BatchJobClearContext(info, instance, *result)`.
    pub(super) fn job_clear(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let info = arg(args, 0);
        if info == 0 {
            return Ok(INVALID_PARAMETER);
        }
        let job = Job::Clear {
            instance: arg(args, 1) as u32,
            result: arg(args, 2),
        };
        self.append(args, info, CONTROL_RECORD, job)
    }

    /// `BatchJobDecode(info, instance, *in, in size, *out, out size, *result)`.
    pub(super) fn job_decode(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let info = arg(args, 0);
        if info == 0 {
            return Ok(INVALID_PARAMETER);
        }
        let job = Job::Decode {
            instance: arg(args, 1) as u32,
            input: Buffers::One {
                address: arg(args, 2),
                size: arg(args, 3),
            },
            output: Buffers::One {
                address: arg(args, 4),
                size: arg(args, 5),
            },
            result: args.stack(0).unwrap_or(0),
        };
        self.append(args, info, RUN_RECORD, job)
    }

    /// `BatchJobDecodeSplit(info, instance, *in buffers, in count, *out buffers, out count,
    /// *result)`.
    pub(super) fn job_decode_split(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (info, inputs, outputs) = (arg(args, 0), arg(args, 3), arg(args, 5));
        if info == 0 || inputs > MOST_BUFFERS || outputs > MOST_BUFFERS {
            return Ok(INVALID_PARAMETER);
        }
        let job = Job::Decode {
            instance: arg(args, 1) as u32,
            input: Buffers::List {
                address: arg(args, 2),
                count: inputs,
            },
            output: Buffers::List {
                address: arg(args, 4),
                count: outputs,
            },
            result: args.stack(0).unwrap_or(0),
        };
        let size = SPLIT_RECORD + BUFFER_RECORD * (inputs + outputs);
        self.append(args, info, size, job)
    }
}
