//! libSceVideoOut: the port's open and close, and the family's registration.
//! `sceVideoOutOpen(user, bus, index, param)` opens the main bus's one port and answers its
//! handle, 1; the first open maps the guest page that holds the buffer labels and starts the
//! vblank. `sceVideoOutClose` closes it (flip rate 0, no previous buffer).
//! reference-matched: shadPS4Plus `videoout/video_out.cpp:252-284` (an index other than 0
//! INVALID_VALUE; a second open RESOURCE_BUSY), `driver.cpp:43-66` (handle 1; what close
//! resets). A bus other than the main one is refused by name: shadPS4 asserts on it and no
//! reference implements the auxiliary buses.

use std::sync::Arc;

use crate::graphics_host::{GraphicsHost, GuestAccess};
use crate::startup_hle::KernelServices;
use crate::video_out_constants::*;
use crate::video_out_port::{Service, State, is_port};
use crate::{Args, Registry, RegistryError, Value};

#[path = "video_out_display.rs"]
mod display;

const READ_WRITE: u32 = 3;

/// The VideoOut family as registered: what the GnmDriver's submit calls flip through.
#[derive(Clone)]
pub struct VideoOut(pub(crate) State);

/// Registers the VideoOut family against the kernel's event queues; `host` shows the flips and
/// `memory` is the guest memory the labels live in.
pub fn register_video_out(
    registry: &mut Registry,
    kernel: &KernelServices,
    host: Arc<dyn GraphicsHost>,
    memory: Arc<dyn GuestAccess>,
) -> Result<VideoOut, RegistryError> {
    let state = Service::new(host, memory, kernel.clone());
    let service = Arc::clone(&state);
    registry.register(
        LIBRARY,
        "Up36PTk687E",
        "sceVideoOutOpen",
        Arc::new(move |args| open(args, &service).map(Value::Integer)),
    )?;
    let service = Arc::clone(&state);
    registry.register(
        LIBRARY,
        "uquVH4-Du78",
        "sceVideoOutClose",
        Arc::new(move |args| {
            if !is_port(args, 0) {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            let mut port = service.port()?;
            port.open = false;
            port.flip_rate = 0;
            port.previous = -1;
            Ok(Value::Integer(0))
        }),
    )?;
    crate::video_out_buffers::register(registry, &state)?;
    crate::video_out_color::register(registry, &state)?;
    crate::ps5_hle::register_display_buffers(registry, &state)?;
    crate::video_out_flip::register(registry, &state)?;
    crate::video_out_status::register(registry, &state)?;
    crate::video_out_events::register(registry, &state)?;
    crate::video_out_vblank::register(registry, &state)?;
    Ok(VideoOut(state))
}

fn open(args: &dyn Args, service: &State) -> Result<u64, RegistryError> {
    let bus = args.integer(1).unwrap_or(0) as u32;
    if u64::from(bus) != BUS_MAIN {
        return Err(RegistryError::new(
            LIBRARY,
            "sceVideoOutOpen",
            format!("bus type {bus}: only the main bus (0) exists"),
        ));
    }
    if args.integer(2).unwrap_or(0) as u32 != 0 {
        return Ok(INVALID_VALUE);
    }
    {
        let mut port = service.port()?;
        if port.open {
            return Ok(RESOURCE_BUSY);
        }
        if port.labels == 0 {
            let page = args.map_memory(0, LABEL_PAGE, READ_WRITE, 0, u64::MAX, LABEL_PAGE)?;
            args.write_memory(page, &[0u8; BUFFERS * 8])?;
            port.labels = page;
        }
        port.open = true;
    }
    crate::video_out_vblank::start(service)?;
    Ok(HANDLE)
}
