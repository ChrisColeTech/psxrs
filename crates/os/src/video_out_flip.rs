//! Flips: `sceVideoOutSubmitFlip` shows a registered buffer (index -1: a blank frame) and queues
//! the flip; the oldest queued flip completes once presented if its flip-rate interval has
//! passed, else at the vblank where it has (`pacing.rs`, `video_out_vblank.rs`): that is when
//! the flip status, the flip event and the labels change. `sceVideoOutIsFlipPending` and
//! `sceVideoOutSetFlipRate` beside it. The GnmDriver's submit-and-flip enters through `submit`
//! with `end_of_pipe` set.
//!
//! A CPU flip (`sceVideoOutSubmitFlip`) is shown at a vblank whatever the GPU is doing, so it
//! completes by the flip rate alone while its present still runs in order after the work
//! before it (a host holds the guest while it is a frame behind). `PSXRS_CPU_FLIP_IN_ORDER=1`
//! makes it wait for its present, as a submit-and-flip does (as AnyPS5's switch).
//! reference-matched: shadPS4Plus `videoout/video_out.cpp:117-155` (index outside -1..=15 or an
//! unregistered slot INVALID_INDEX; a full queue FLIP_QUEUE_FULL; any flip mode is taken),
//! `driver.cpp:157-197` (completion: count, process time, tsc, argument, current buffer, the
//! GPU-queue and pending counts, the flip event with `6 | argument << 16`, the previous
//! buffer's label reset), `:213-247` (queue full when the pending flips reach the registered
//! buffers; a blank flip is never refused).

pub(crate) mod pacing;

use std::sync::Arc;
use std::time::Instant;

use crate::event_queue_system::{FILTER_VIDEO_OUT, trigger};
use crate::services::platform;
use crate::video_out_constants::*;
use crate::video_out_port::{PendingFlip, Service, State, is_port, process_time};
use crate::{Registry, RegistryError, Surface, Value};

pub(crate) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    let service = Arc::clone(state);
    registry.register(
        LIBRARY,
        "U46NwOiJpys",
        "sceVideoOutSubmitFlip",
        Arc::new(move |args| {
            if !is_port(args, 0) {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            let index = args.integer(1).unwrap_or(0) as u32 as i32;
            let argument = args.integer(3).unwrap_or(0) as i64;
            submit(&service, index, argument, false).map(Value::Integer)
        }),
    )?;
    let service = Arc::clone(state);
    registry.register(
        LIBRARY,
        "zgXifHT9ErY",
        "sceVideoOutIsFlipPending",
        Arc::new(move |args| {
            if !is_port(args, 0) {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            let port = service.port()?;
            Ok(Value::Integer(
                (port.pending.len() + port.presenting) as u64,
            ))
        }),
    )?;
    let service = Arc::clone(state);
    registry.register(
        LIBRARY,
        "CBiu4mCE1DA",
        "sceVideoOutSetFlipRate",
        Arc::new(move |args| {
            if !is_port(args, 0) {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            service.port()?.flip_rate = args.integer(1).unwrap_or(0) as u32 as i32;
            Ok(Value::Integer(0))
        }),
    )
}

/// Whether a flip of slot `index` would be taken now: its surface (none for a blank frame), or
/// the error code `sceVideoOutSubmitFlip` answers.
pub(crate) fn accepted(
    service: &Service,
    index: i32,
) -> Result<Result<Option<Surface>, u64>, RegistryError> {
    if !(-1..BUFFERS as i32).contains(&index) {
        return Ok(Err(INVALID_INDEX));
    }
    let port = service.port()?;
    let surface = usize::try_from(index)
        .ok()
        .and_then(|slot| port.surface(slot));
    if index != -1 && surface.is_none() {
        return Ok(Err(INVALID_INDEX));
    }
    // A flip handed to the GPU and not presented yet is queued too (`submit`).
    if index != -1 && port.pending.len() + port.presenting >= port.registered() {
        return Ok(Err(FLIP_QUEUE_FULL));
    }
    Ok(Ok(surface))
}

/// Whether a CPU flip waits for its present (`PSXRS_CPU_FLIP_IN_ORDER=1`), read once.
fn cpu_flips_in_order() -> bool {
    static IN_ORDER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *IN_ORDER.get_or_init(|| std::env::var_os(CPU_FLIP_IN_ORDER_ENV).is_some_and(|it| it == "1"))
}

/// Presents slot `index` (or a blank frame) after what was submitted before, and queues its
/// flip: a submit-and-flip's once presented (pending until then), a CPU flip's now.
pub(crate) fn submit(
    service: &State,
    index: i32,
    argument: i64,
    end_of_pipe: bool,
) -> Result<u64, RegistryError> {
    let surface = match accepted(service, index)? {
        Ok(surface) => surface,
        Err(code) => return Ok(code),
    };
    if crate::ps5_hle::present(service, index, surface)? {
        return presented(service, index, argument, end_of_pipe).map(|()| 0);
    }
    if !end_of_pipe && !cpu_flips_in_order() {
        // Held here while the host is a frame behind; queued once the present is.
        let then: crate::Presented = Box::new(|shown| shown);
        service
            .host
            .present_then(surface.as_ref(), &*service.memory, then)?;
        return presented(service, index, argument, false).map(|()| 0);
    }
    service.port()?.presenting += 1;
    let after = Arc::clone(service);
    let then: crate::Presented = Box::new(move |shown| {
        let mut port = after.port()?;
        port.presenting = port.presenting.saturating_sub(1);
        drop(port);
        shown?;
        presented(&after, index, argument, end_of_pipe)
    });
    service
        .host
        .present_then(surface.as_ref(), &*service.memory, then)?;
    Ok(0)
}

/// The flip of a presented buffer is queued, and completes now if the flip rate allows.
fn presented(
    service: &Service,
    index: i32,
    argument: i64,
    end_of_pipe: bool,
) -> Result<(), RegistryError> {
    let mut port = service.port()?;
    port.gpu_queued += i32::from(end_of_pipe);
    port.submit_tsc = platform::read_tsc();
    port.pending.push_back(PendingFlip {
        index,
        argument,
        end_of_pipe,
    });
    drop(port);
    // Presented: it completes now if the flip rate allows (`pacing.rs`).
    complete(service, Instant::now(), false)
}

/// Completes the oldest queued flip, if any, when the flip rate allows one at `at` (a vblank
/// tick's time, or a present's).
pub(crate) fn complete(service: &Service, at: Instant, tick: bool) -> Result<(), RegistryError> {
    let mut port = service.port()?;
    // A tick completes before it is counted (`video_out_vblank::tick`), in its own vblank.
    let vblank = port.vblank_count + u64::from(tick);
    if port.pending.is_empty() || !port.pacer.due(port.flip_rate, at, vblank) {
        return Ok(());
    }
    let Some(flip) = port.pending.pop_front() else {
        return Ok(());
    };
    port.pacer.completed(at, vblank);
    port.flip_count += 1;
    port.flip_time = process_time();
    port.flip_tsc = platform::read_tsc();
    port.flip_argument = flip.argument;
    port.current = flip.index;
    port.gpu_queued -= i32::from(flip.end_of_pipe);
    let previous = port.previous;
    port.previous = flip.index;
    if previous != -1 {
        service.set_label(&port, previous, 0)?;
    }
    let queues = port.flip_queues.clone();
    drop(port);
    let hint = EVENT_FLIP | (flip.argument as u64) << 16;
    for queue in queues {
        trigger(
            &service.kernel.queues,
            queue,
            EVENT_FLIP,
            FILTER_VIDEO_OUT,
            hint,
        )?;
    }
    Ok(())
}
