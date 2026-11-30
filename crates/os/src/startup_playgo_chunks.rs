//! PlayGo chunk queries over the parsed `playgo-chunk.dat`: the chunk ids, each chunk's locus
//! (every chunk of a dump is LocalFast) and the progress of a set of chunks (all of each chunk's
//! bytes are present). reference-matched: shadPS4Plus `src/core/libraries/playgo/playgo.cpp:40-73,
//! 138-209`, `playgo_types.h:13-17,34-37`.

use std::sync::Arc;

use crate::startup_playgo::{
    BAD_POINTER, BAD_SIZE, NOT_SUPPORTED, PlayGoState, Shared, with_handle,
};
use crate::startup_playgo_settings::refusal;
use crate::{Args, Registry, RegistryError};

const LIBRARY: &str = "libScePlayGo";
const BAD_CHUNK_ID: u64 = 0x80b2_000c;
const LOCAL_FAST: u8 = 3;
const NOT_DOWNLOADED: u8 = 0;

pub(crate) fn register(registry: &mut Registry, shared: &Shared) -> Result<(), RegistryError> {
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "73fF1MFU8hA",
        "scePlayGoGetChunkId",
        Arc::new(move |args| {
            let list = args.integer(1).unwrap_or(0);
            let wanted = args.integer(2).unwrap_or(0) as u32;
            let entries = args.integer(3).unwrap_or(0);
            let refused = if entries == 0 {
                Some(BAD_POINTER)
            } else {
                (list != 0 && wanted == 0).then_some(BAD_SIZE)
            };
            with_handle(args, &state, "scePlayGoGetChunkId", refused, |current| {
                let count = chunk_count(current);
                let written = if list == 0 { count } else { count.min(wanted) };
                if list != 0 {
                    for id in 0..written {
                        args.write_memory(list + u64::from(id) * 2, &(id as u16).to_le_bytes())?;
                    }
                }
                args.write_memory(entries, &written.to_le_bytes())?;
                Ok(0)
            })
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "uWIYLFkkwqk",
        "scePlayGoGetLocus",
        Arc::new(move |args| {
            let name = "scePlayGoGetLocus";
            with_handle(
                args,
                &state,
                name,
                refusal(args, &[1, 3], Some(2)),
                |current| {
                    if current.table.file_size == 0 {
                        return Ok(NOT_SUPPORTED);
                    }
                    let output = args.integer(3).unwrap_or(0);
                    for index in 0..args.integer(2).unwrap_or(0) as u32 {
                        let known = chunk_id(args, index)? < chunk_count(current);
                        let locus = if known { LOCAL_FAST } else { NOT_DOWNLOADED };
                        args.write_memory(output + u64::from(index), &[locus])?;
                        if !known {
                            return Ok(BAD_CHUNK_ID);
                        }
                    }
                    Ok(0)
                },
            )
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "-RJWNMK3fC8",
        "scePlayGoGetProgress",
        Arc::new(move |args| {
            let name = "scePlayGoGetProgress";
            with_handle(
                args,
                &state,
                name,
                refusal(args, &[1, 3], Some(2)),
                |current| {
                    if current.table.file_size == 0 {
                        return Ok(BAD_CHUNK_ID);
                    }
                    let output = args.integer(3).unwrap_or(0);
                    args.write_memory(output, &[0; 16])?;
                    let mut total = 0u64;
                    for index in 0..args.integer(2).unwrap_or(0) as u32 {
                        let id = chunk_id(args, index)?;
                        let Some(chunk) = current.table.chunks.get(id as usize) else {
                            return Ok(BAD_CHUNK_ID);
                        };
                        total = total.saturating_add(chunk.total_size);
                    }
                    let mut progress = [0u8; 16];
                    progress[..8].copy_from_slice(&total.to_le_bytes());
                    progress[8..].copy_from_slice(&total.to_le_bytes());
                    args.write_memory(output, &progress)?;
                    Ok(0)
                },
            )
        }),
    )
}

/// The chunks a title declares; none when it does not use PlayGo.
fn chunk_count(state: &PlayGoState) -> u32 {
    if state.table.file_size == 0 {
        return 0;
    }
    state.table.chunks.len() as u32
}

/// Entry `index` of the guest's u16 chunk-id list (argument 1).
fn chunk_id(args: &dyn Args, index: u32) -> Result<u32, RegistryError> {
    let mut id = [0u8; 2];
    args.read_memory(args.integer(1).unwrap_or(0) + u64::from(index) * 2, &mut id)?;
    Ok(u32::from(u16::from_le_bytes(id)))
}
