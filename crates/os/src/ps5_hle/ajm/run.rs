//! Running one job when its batch starts: the inputs gathered from guest memory, the instance's
//! decoder run, the PCM scattered over the output buffers, and the result written.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/mod.rs` (a result of `{result, internal}`; the
//! decode forms add the stream block `{consumed i32, written i32, total samples u64}` and the
//! multiple-frames block `{frames u32}`, 32 bytes; an unknown instance or unreadable buffers
//! fail the job's result with INVALID_PARAMETER; at most 64 MiB a job).

use std::collections::HashMap;

use super::instances::Instance;
use super::jobs::{Buffers, Job, MOST_BUFFERS};
use super::stream::{INVALID_PARAMETER, Outcome};
use crate::{Args, RegistryError};

const MOST_BYTES: u64 = 64 << 20;
const MOST_PARAMS: u64 = 4096;
const RESULT_BYTES: usize = 8;
const DECODE_RESULT_BYTES: usize = 32;

/// (address, size) of each buffer; `None` when the list cannot be read or is too large.
fn buffers(args: &dyn Args, buffers: Buffers) -> Option<Vec<(u64, u64)>> {
    let list = match buffers {
        Buffers::One { address, size } => vec![(address, size)],
        Buffers::List { address, count } if count <= MOST_BUFFERS => {
            let mut bytes = vec![0; count as usize * 16];
            args.read_memory(address, &mut bytes).ok()?;
            let pairs = bytes.as_chunks::<16>().0.iter();
            let word = |bytes: &[u8]| u64::from_le_bytes(bytes.try_into().unwrap_or([0; 8]));
            pairs
                .map(|pair| (word(&pair[..8]), word(&pair[8..])))
                .collect()
        }
        Buffers::List { .. } => return None,
    };
    let total = list
        .iter()
        .try_fold(0u64, |sum, (_, size)| sum.checked_add(*size))?;
    (total <= MOST_BYTES).then_some(list)
}

fn gather(args: &dyn Args, list: &[(u64, u64)]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for (address, size) in list.iter().filter(|(_, size)| *size != 0) {
        let start = bytes.len();
        bytes.resize(start + *size as usize, 0);
        args.read_memory(*address, &mut bytes[start..]).ok()?;
    }
    Some(bytes)
}

fn scatter(args: &dyn Args, list: &[(u64, u64)], bytes: &[u8]) -> bool {
    let mut at = 0;
    for (address, size) in list {
        let count = (*size as usize).min(bytes.len().saturating_sub(at));
        if count != 0 && args.write_memory(*address, &bytes[at..at + count]).is_err() {
            return false;
        }
        at += *size as usize;
    }
    true
}

fn write_result(args: &dyn Args, address: u64, outcome: &Outcome, decode: bool) {
    if address == 0 {
        return;
    }
    let mut block = [0; DECODE_RESULT_BYTES];
    block[..4].copy_from_slice(&outcome.result.to_le_bytes());
    block[4..8].copy_from_slice(&outcome.internal.to_le_bytes());
    let consumed = outcome.consumed.min(i32::MAX as usize) as i32;
    let written = outcome.written.min(i32::MAX as usize) as i32;
    block[8..12].copy_from_slice(&consumed.to_le_bytes());
    block[12..16].copy_from_slice(&written.to_le_bytes());
    block[16..24].copy_from_slice(&outcome.total.to_le_bytes());
    block[24..28].copy_from_slice(&outcome.frames.to_le_bytes());
    let size = if decode {
        DECODE_RESULT_BYTES
    } else {
        RESULT_BYTES
    };
    if args.write_memory(address, &block[..size]).is_err() {
        eprintln!("ajm: a job's result at {address:#x} could not be written");
    }
}

fn decode(
    instance: &mut Instance,
    args: &dyn Args,
    input: Buffers,
    output: Buffers,
) -> Result<Outcome, RegistryError> {
    let (Some(inputs), Some(outputs)) = (buffers(args, input), buffers(args, output)) else {
        return Ok(Outcome::failed(INVALID_PARAMETER));
    };
    let Some(input) = gather(args, &inputs) else {
        return Ok(Outcome::failed(INVALID_PARAMETER));
    };
    let room = outputs.iter().map(|(_, size)| *size as usize).sum();
    let mut pcm = vec![0; room];
    let outcome = instance.decoder.decode(&input, &mut pcm, true)?;
    if !scatter(args, &outputs, &pcm[..outcome.written]) {
        return Ok(Outcome::failed(INVALID_PARAMETER));
    }
    Ok(outcome)
}

/// Runs `job`; a host failure stops the run (`Err`), anything else is the job's result.
pub(super) fn run(
    instances: &mut HashMap<u32, Instance>,
    args: &dyn Args,
    job: &Job,
) -> Result<(), RegistryError> {
    let (id, result, decoding) = match *job {
        Job::Initialize {
            instance, result, ..
        }
        | Job::Clear { instance, result } => (instance, result, false),
        Job::Decode {
            instance, result, ..
        } => (instance, result, true),
    };
    let Some(instance) = instances.get_mut(&id) else {
        write_result(args, result, &Outcome::failed(INVALID_PARAMETER), decoding);
        return Ok(());
    };
    let outcome = match *job {
        Job::Initialize { params, size, .. } => {
            let size = if params == 0 {
                0
            } else {
                size.min(MOST_PARAMS)
            };
            let mut bytes = vec![0; size as usize];
            if size != 0 && args.read_memory(params, &mut bytes).is_err() {
                Outcome::failed(INVALID_PARAMETER)
            } else {
                instance.decoder.initialize(&bytes)?
            }
        }
        Job::Clear { .. } => {
            instance.decoder.reset();
            Outcome::default()
        }
        Job::Decode { input, output, .. } => decode(instance, args, input, output)?,
    };
    write_result(args, result, &outcome, decoding);
    Ok(())
}
