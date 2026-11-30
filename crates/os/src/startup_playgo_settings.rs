//! PlayGo settings and the download list: install speed, language mask, ETA, to-do lists and
//! prefetch. A dump is fully installed, so the ETA is 0 and the to-do list is empty.
//! reference-matched: shadPS4Plus `src/core/libraries/playgo/playgo.cpp:75-136,211-229,288-376`.

use std::sync::Arc;
use std::time::Instant;

use crate::startup_playgo::{
    BAD_POINTER, BAD_SIZE, INVALID_ARGUMENT, PlayGoState, Shared, TRICKLE, with_handle,
};
use crate::{Args, Registry, RegistryError};

const LIBRARY: &str = "libScePlayGo";
const BAD_LOCUS: u64 = 0x80b2_0010;
/// `OrbisPlayGoLocus`: NotDownloaded, LocalSlow, LocalFast.
const LOCI: [u8; 3] = [0, 2, 3];
/// `OrbisPlayGoInstallSpeed`: Suspended (0), Trickle (1), Full (2).
const SPEEDS: u64 = 3;
const SUSPENDED: u32 = 0;
const SUSPEND_SECONDS: u64 = 30;

/// The install speed, with a Suspended speed returned to Trickle after 30 s.
fn current_speed(state: &mut PlayGoState) -> u32 {
    if state.speed == SUSPENDED && state.speed_set.elapsed().as_secs() > SUSPEND_SECONDS {
        state.speed = TRICKLE;
    }
    state.speed
}

/// The argument refusal shadPS4 checks after the handle: a null pointer, then a zero count.
pub(crate) fn refusal(args: &dyn Args, pointers: &[usize], count: Option<usize>) -> Option<u64> {
    if pointers
        .iter()
        .any(|index| args.integer(*index).unwrap_or(0) == 0)
    {
        return Some(BAD_POINTER);
    }
    count
        .filter(|index| args.integer(*index).unwrap_or(0) as u32 == 0)
        .map(|_| BAD_SIZE)
}

pub(crate) fn register(registry: &mut Registry, shared: &Shared) -> Result<(), RegistryError> {
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "rvBSfTimejE",
        "scePlayGoGetInstallSpeed",
        Arc::new(move |args| {
            let name = "scePlayGoGetInstallSpeed";
            with_handle(args, &state, name, refusal(args, &[1], None), |current| {
                let speed = current_speed(current);
                args.write_memory(args.integer(1).unwrap_or(0), &speed.to_le_bytes())?;
                Ok(0)
            })
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "4AAcTU9R3XM",
        "scePlayGoSetInstallSpeed",
        Arc::new(move |args| {
            with_handle(args, &state, "scePlayGoSetInstallSpeed", None, |current| {
                let speed = u64::from(args.integer(1).unwrap_or(u64::MAX) as u32);
                if speed >= SPEEDS {
                    return Ok(INVALID_ARGUMENT);
                }
                current.speed = speed as u32;
                current.speed_set = Instant::now();
                Ok(0)
            })
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "3OMbYZBaa50",
        "scePlayGoGetLanguageMask",
        Arc::new(move |args| {
            let name = "scePlayGoGetLanguageMask";
            with_handle(args, &state, name, refusal(args, &[1], None), |current| {
                let output = args.integer(1).unwrap_or(0);
                args.write_memory(output, &current.language_mask.to_le_bytes())?;
                Ok(0)
            })
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "LosLlHOpNqQ",
        "scePlayGoSetLanguageMask",
        Arc::new(move |args| {
            with_handle(args, &state, "scePlayGoSetLanguageMask", None, |current| {
                current.language_mask = args.integer(1).unwrap_or(0);
                Ok(0)
            })
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "v6EZ-YWRdMs",
        "scePlayGoGetEta",
        Arc::new(move |args| {
            let name = "scePlayGoGetEta";
            with_handle(args, &state, name, refusal(args, &[1, 3], Some(2)), |_| {
                args.write_memory(args.integer(3).unwrap_or(0), &0i64.to_le_bytes())?;
                Ok(0)
            })
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "Nn7zKwnA5q0",
        "scePlayGoGetToDoList",
        Arc::new(move |args| {
            let name = "scePlayGoGetToDoList";
            with_handle(args, &state, name, refusal(args, &[1, 3], Some(2)), |_| {
                args.write_memory(args.integer(3).unwrap_or(0), &0u32.to_le_bytes())?;
                Ok(0)
            })
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "gUPGiOQ1tmQ",
        "scePlayGoSetToDoList",
        Arc::new(move |args| {
            let name = "scePlayGoSetToDoList";
            with_handle(args, &state, name, refusal(args, &[1], Some(2)), |_| Ok(0))
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "-Q1-u1a7p0g",
        "scePlayGoPrefetch",
        Arc::new(move |args| {
            let name = "scePlayGoPrefetch";
            with_handle(args, &state, name, refusal(args, &[1], Some(2)), |_| {
                let locus = args.integer(3).unwrap_or(u64::MAX) as u8;
                Ok(if LOCI.contains(&locus) { 0 } else { BAD_LOCUS })
            })
        }),
    )
}
