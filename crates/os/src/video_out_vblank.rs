//! The vblank: one thread ticks at 59.94 Hz from the port's first open until the lifecycle stop.
//! Each tick completes a queued flip when the flip rate allows (`video_out_flip/pacing.rs`),
//! then counts the vblank, stamps its time, wakes `sceVideoOutWaitVblank` and raises the vblank
//! event on every queue that added it. `sceVideoOutWaitVblank` returns at the next tick.
//! reference-matched: shadPS4Plus `videoout/driver.cpp:265-333` (the present thread: order of
//! the flip, the count and the event; the vblank event carries no hint),
//! `video_out.cpp:330-340` (the wait).

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::event_queue_system::{FILTER_VIDEO_OUT, trigger};
use crate::services::platform;
use crate::startup_blocking::step;
use crate::video_out_constants::*;
use crate::video_out_port::{Service, State, is_port, process_time};
use crate::{Registry, RegistryError, Value};

pub(crate) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    let service = Arc::clone(state);
    registry.register(
        LIBRARY,
        "j6RaAUlaLv0",
        "sceVideoOutWaitVblank",
        Arc::new(move |args| {
            if !is_port(args, 0) {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            let mut port = service.port()?;
            let seen = port.vblank_count;
            while port.vblank_count == seen {
                let name = "sceVideoOutWaitVblank";
                port = step(&service.kernel.sync, &service.changed, port, None, name)?.0;
            }
            Ok(Value::Integer(0))
        }),
    )
}

/// Starts the tick thread once.
pub(crate) fn start(state: &State) -> Result<(), RegistryError> {
    {
        let mut port = state.port()?;
        if port.ticking {
            return Ok(());
        }
        port.ticking = true;
    }
    let service = Arc::clone(state);
    std::thread::Builder::new()
        .name("video-out-vblank".to_owned())
        .spawn(move || run(&service))
        .map(|_| ())
        .map_err(|error| RegistryError::new(LIBRARY, "vblank thread", error.to_string()))
}

fn run(service: &Service) {
    let period = Duration::from_nanos(VBLANK_NANOS);
    let mut next = Instant::now() + period;
    while !service.kernel.sync.stopped() {
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > period * 4 {
            // the host stalled: vblanks that nobody could have seen are not replayed
            next = now;
        }
        let at = next;
        next += period;
        if let Err(error) = tick(service, at) {
            eprintln!("{LIBRARY}: vblank stopped: {error}");
            return;
        }
    }
}

/// One vblank, at its scheduled time `at`: the oldest queued flip completes if the flip rate
/// allows one now (`video_out_flip/pacing.rs`), then the count, the time and the event.
pub(crate) fn tick(service: &Service, at: Instant) -> Result<(), RegistryError> {
    crate::video_out_flip::complete(service, at, true)?;
    let queues = {
        let mut port = service.port()?;
        port.vblank_count += 1;
        port.vblank_time = process_time();
        port.vblank_tsc = platform::read_tsc();
        port.vblank_queues.clone()
    };
    service.changed.notify_all();
    for queue in queues {
        trigger(
            &service.kernel.queues,
            queue,
            EVENT_VBLANK,
            FILTER_VIDEO_OUT,
            0,
        )?;
    }
    Ok(())
}
