//! The graphics calls the os makes, at the call or on the command thread (`queue.rs`).
//!
//! **Queued:** submits and the driver's own packets; a flip's present (a frame's end), whose
//! `then` queues the os's flip after it. **Held:** a flip and `sceGnmSubmitDone` wait while
//! more than `queue::AHEAD` frames are ahead. **At the call, after the queue:** a present
//! made without `then`, and a PS5 buffer's rendered check, which must see the work before them
//! done. On the command thread itself, everything runs at the call.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, RegistryError, Surface};

use super::super::frame_rows::{measure, measure_when};
use super::super::graphics_rate::Kind;
use super::Graphics;
use super::queue::AHEAD;
use crate::constants::play;

pub(super) fn present(
    graphics: &Graphics,
    surface: Option<&Surface>,
    memory: &dyn GuestAccess,
) -> Result<(), RegistryError> {
    let host = graphics.host()?;
    graphics.settled()?;
    measure(Kind::Flip, || host.present(surface, memory))
}

pub(super) fn present_then(
    graphics: &Graphics,
    surface: Option<&Surface>,
    memory: &dyn GuestAccess,
    then: os::Presented,
) -> Result<(), RegistryError> {
    let host = Arc::clone(graphics.host()?);
    let Some(active) = graphics.queue.active()? else {
        return then(measure(Kind::Flip, || host.present(surface, memory)));
    };
    if active.thread.on_thread() {
        return then(measure(Kind::Flip, || host.present(surface, memory)));
    }
    active.thread.wait_ahead(AHEAD)?;
    let (surface, guest) = (surface.copied(), active.memory);
    active.thread.push_frame(Box::new(move || {
        then(measure(Kind::Flip, || {
            host.present(surface.as_ref(), &*guest)
        }))
    }))
}

pub(super) fn present_rendered(
    graphics: &Graphics,
    surface: &Surface,
) -> Result<bool, RegistryError> {
    let host = graphics.host()?;
    graphics.settled()?;
    // When it shows nothing, the flip goes on to `present`, which counts it.
    let counted = |shown: &Result<bool, RegistryError>| *shown == Ok(true);
    measure_when(Kind::Flip, || host.present_rendered(surface), counted)
}

pub(super) fn submit(
    graphics: &Graphics,
    buffers: &[(CommandBuffer, CommandBuffer)],
    memory: &dyn GuestAccess,
) -> Result<Vec<GraphicsEvent>, RegistryError> {
    let host = Arc::clone(graphics.host()?);
    dump(graphics, buffers, memory)?;
    let Some(active) = graphics.queue.active()? else {
        return measure(Kind::Submit, || host.submit(buffers, memory));
    };
    // The descriptors are copied, not the words: the console's GPU reads those later too.
    let (buffers, guest, events) = (buffers.to_vec(), active.memory, active.events);
    // With nothing queued after it, what the runs put off lands, and raises its interrupts
    // (on a device whose labels land by event, what is done; its thread lands the rest).
    let (idle_host, idle_guest, idle_events) =
        (Arc::clone(&host), Arc::clone(&guest), Arc::clone(&events));
    active.thread.on_idle(Box::new(move || {
        let landed = idle_host.land_idle(&*idle_guest);
        for event in landed.map_err(|error| error.into_registry("land"))? {
            idle_events(event)?;
        }
        Ok(())
    }));
    let job = move || {
        // What a run puts off lands when its draws are done, not when a later run asks.
        host.land_as_done(&guest, &events)?;
        for event in host.submit_ahead(&buffers, &*guest)? {
            events(event)?;
        }
        Ok(())
    };
    measure(Kind::Submit, || active.thread.push(Box::new(job)))?;
    Ok(Vec::new())
}

/// With `PSXRS_X6_SUBMIT_DUMP`: each draw command buffer's bytes as
/// `submit-<n>-<index>.bin` in that folder, written at the submit, before anything executes.
fn dump(
    graphics: &Graphics,
    buffers: &[(CommandBuffer, CommandBuffer)],
    memory: &dyn GuestAccess,
) -> Result<(), RegistryError> {
    let submit = graphics.submits.fetch_add(1, Ordering::Relaxed);
    let Some(folder) = std::env::var_os(play::SUBMIT_DUMP_ENV) else {
        return Ok(());
    };
    let folder = std::path::PathBuf::from(folder);
    let failed = |error: std::io::Error| {
        let detail = format!("{}: {error}", folder.display());
        RegistryError::new("gpu", "submit dump", detail)
    };
    std::fs::create_dir_all(&folder).map_err(failed)?;
    for (index, (draw, _)) in buffers.iter().enumerate() {
        let mut bytes = vec![0u8; draw.bytes as usize];
        memory.read(draw.address, &mut bytes)?;
        let name = format!("submit-{submit:04}-{index}.bin");
        std::fs::write(folder.join(name), bytes).map_err(failed)?;
    }
    Ok(())
}

pub(super) fn execute(
    graphics: &Graphics,
    words: &[u32],
    memory: &dyn GuestAccess,
) -> Result<(), RegistryError> {
    let host = Arc::clone(graphics.host()?);
    let Some(active) = graphics.queue.active()? else {
        return host.execute(words, memory);
    };
    let (words, guest) = (words.to_vec(), active.memory);
    active
        .thread
        .push(Box::new(move || host.execute(&words, &*guest)))
}

pub(super) fn frame_done(graphics: &Graphics) -> Result<(), RegistryError> {
    let host = graphics.host()?;
    if let Some(thread) = graphics.queue.other_thread() {
        thread.wait_ahead(AHEAD)?;
    }
    host.frame_done()
}
