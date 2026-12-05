//! The PS5's flip pairing and latency calls on the VideoOut port.
//!
//! - `SetFlipMaster(handle, master)`: pairs one port's flips with another's. psxrs serves one
//!   port (the main bus), so the two handles are never two open ports: a handle that is not
//!   the open port is INVALID_HANDLE, the port as its own master UNSUPPORTED_OPERATION.
//!   `ClearFlipMaster(handle)`: the port has no master to clear, UNSUPPORTED_OPERATION.
//! - `LatencyMeasureSetStartPoint(handle, flipArg)`: records when the frame that flips with
//!   `flipArg` started (the process clock), the last 64 kept.
//! - `LatencyControlWaitBeforeInput(handle, control *, timeout *)`: the 32-byte control is
//!   the wait (0: until at most `target` flips are queued; 1: until the flip with argument
//!   `target` has completed), then `extra` microseconds (at most 100,000); padding and
//!   reserved must be zero (INVALID_VALUE), a null control is INVALID_ADDRESS. The timeout, if
//!   given, is microseconds in and the time left out (0 and TIMED_OUT when it runs out).
//!   The wait by flip argument stops by name: the port keeps no record of which arguments'
//!   flips completed (that is the flip path's, `video_out_flip`).
//!
//! reference-matched: rps5e `videoout/exports.rs:319-342` (SetFlipMaster's checks and codes),
//! `:600-694` (the control layout, its checks, the waits, the timeout written back, the start
//! points), `videoout/mod.rs:56-74` (codes); AnyPS5 `libSceVideoOut/src/Output.cpp:328-342`
//! (ClearFlipMaster of a port without a master `0x8029001c`, SetFlipMaster's handle check).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::startup_blocking::step;
use crate::video_out_constants::*;
use crate::video_out_port::{State, is_port, process_time};
use crate::{Args, Registry, RegistryError, Value};

const UNSUPPORTED_OPERATION: u64 = 0x8029_001c;
const TIMED_OUT: u64 = 0x8002_003c;
const CONTROL_BYTES: usize = 0x20;
const BY_QUEUED_FLIPS: u32 = 0;
const BY_FLIP_ARGUMENT: u32 = 1;
const MAX_EXTRA_MICROS: u32 = 100_000;
const START_POINTS: usize = 64;
const WAIT: &str = "sceVideoOutLatencyControlWaitBeforeInput";

type Starts = Arc<Mutex<VecDeque<(i64, u64)>>>;

pub(super) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    let service = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "WkYtyOg30do",
        "sceVideoOutSetFlipMaster",
        2,
        Arc::new(move |args| {
            let open = service.port()?.open;
            let both = open && is_port(args, 0) && is_port(args, 1);
            Ok(Value::Integer(if both {
                UNSUPPORTED_OPERATION
            } else {
                INVALID_HANDLE
            }))
        }),
    )?;
    let service = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "T0ynQY3mH-0",
        "sceVideoOutClearFlipMaster",
        1,
        Arc::new(move |args| {
            let ours = service.port()?.open && is_port(args, 0);
            Ok(Value::Integer(if ours {
                UNSUPPORTED_OPERATION
            } else {
                INVALID_HANDLE
            }))
        }),
    )?;
    let starts = Starts::default();
    let (service, kept) = (Arc::clone(state), Arc::clone(&starts));
    registry.register_with_arity(
        LIBRARY,
        "MCJ8SkzsQxY",
        "sceVideoOutLatencyMeasureSetStartPoint",
        2,
        Arc::new(move |args| {
            if !(service.port()?.open && is_port(args, 0)) {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            let mut kept = kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if kept.len() == START_POINTS {
                kept.pop_front();
            }
            kept.push_back((args.integer(1).unwrap_or(0) as i64, process_time()));
            Ok(Value::Integer(0))
        }),
    )?;
    let service = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "eb-gvTYQcoY",
        WAIT,
        3,
        Arc::new(move |args| wait_before_input(args, &service).map(Value::Integer)),
    )
}

fn wait_before_input(args: &dyn Args, service: &State) -> Result<u64, RegistryError> {
    let (control, timeout) = (args.integer(1).unwrap_or(0), args.integer(2).unwrap_or(0));
    if !(service.port()?.open && is_port(args, 0)) {
        return Ok(INVALID_HANDLE);
    }
    if control == 0 {
        return Ok(INVALID_ADDRESS);
    }
    let mut bytes = [0u8; CONTROL_BYTES];
    args.read_memory(control, &mut bytes)?;
    let word =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let wide = |at: usize| u64::from(word(at)) | u64::from(word(at + 4)) << 32;
    let (mode, target, extra) = (word(0), wide(8) as i64, word(0x10));
    let reserved = word(4) != 0 || word(0x14) != 0 || wide(0x18) != 0;
    if mode > BY_FLIP_ARGUMENT || target < 0 || extra > MAX_EXTRA_MICROS || reserved {
        return Ok(INVALID_VALUE);
    }
    if mode != BY_QUEUED_FLIPS {
        let detail = format!("the wait for the flip with argument {target}");
        return Err(RegistryError::new("Unimplemented", WAIT, detail));
    }
    let deadline = match timeout {
        0 => None,
        _ => {
            let mut micros = [0u8; 4];
            args.read_memory(timeout, &mut micros)?;
            let micros = u64::from(u32::from_le_bytes(micros));
            Some(Instant::now() + Duration::from_micros(micros))
        }
    };
    let mut port = service.port()?;
    while (port.pending.len() + port.presenting) as i64 > target {
        let (held, late) = step(&service.kernel.sync, &service.changed, port, deadline, WAIT)?;
        port = held;
        if late {
            args.write_memory(timeout, &0u32.to_le_bytes())?;
            return Ok(TIMED_OUT);
        }
    }
    drop(port);
    let extra = Duration::from_micros(u64::from(extra));
    let left = deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()));
    if let Some(left) = left.filter(|left| *left < extra) {
        std::thread::sleep(left);
        args.write_memory(timeout, &0u32.to_le_bytes())?;
        return Ok(TIMED_OUT);
    }
    std::thread::sleep(extra);
    if let Some(deadline) = deadline {
        let left = deadline
            .saturating_duration_since(Instant::now())
            .as_micros();
        let left = u32::try_from(left).unwrap_or(u32::MAX);
        args.write_memory(timeout, &left.to_le_bytes())?;
    }
    Ok(0)
}
