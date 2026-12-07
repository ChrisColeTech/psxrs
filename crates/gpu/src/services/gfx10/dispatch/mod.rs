//! `DISPATCH_DIRECT` and `DISPATCH_INDIRECT` on the device, on the graphics queue and on a
//! compute queue alike.
//!
//! **Order.** A dispatch runs at its packet, to its end, before the next packet: buffers run
//! in order on the submitting thread, and a compute queue's buffer runs between graphics
//! buffers (`submission.rs`). So a dispatch sees what every packet before it wrote, and every
//! packet after it sees what it wrote, which is what the packets' acquire/release pairs ask
//! for and more. A draw recorded before it read its memory when it was recorded, and no draw
//! writes guest memory, so no draw has to be finished first. A dispatch with images runs on
//! the renderer's device after the draws recorded before it, since one may sample an image
//! it stores to; the device keeps what it stores (`renderer/gfx10/dispatch_images.rs`).
//! **What else runs at the same time** (`OtherWork`), which the check needs:
//! - the same queue, other queues and the GPU's own copies: nothing, for the reason above;
//! - the game's threads: what they do is ordered against the GPU by the game's own labels
//!   and waits, on the console as here. A thread that writes memory a running dispatch uses
//!   races on the console too. The check can't see the game's threads, so it is told there
//!   are none; this is the one input that isn't shown by the queue.
//!
//! **The program must compile** (`compile_dispatch`), and the dispatch must pass its check
//! (`DispatchModule::check`): every access in range, no store that another thread's load or
//! store could meet. Otherwise it stops by name. A module that stores nothing changes no
//! memory, so it is compiled and checked but not run.

mod device;
mod guest;
mod guest_rounds;
mod image_numbers;
mod images;
mod keys;
mod program;

use std::sync::Mutex;

use shader::{DispatchMemory, DispatchSize, OtherWork, Work};

use super::{Checked, Outside, State};
use crate::constants::HOST;
use crate::constants::gfx10_dispatch::{FORCE_START_AT_000, START, USE_THREAD_DIMENSIONS};
use crate::formats::pm4;
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::platform::{Compute, DispatchRun, GuestImports};
use crate::services::renderer::gfx10::dispatch_images::dispatch_samplers;
use crate::services::renderer::gfx10::dispatch_targets::Drawn;
use program::{Modules, named, refused};

/// The modules, and the device's compute objects once a dispatch has needed them.
#[derive(Default)]
pub(crate) struct Dispatches(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    modules: Modules,
    compute: Option<Compute>,
    /// Guest memory imported for reads by address (`guest.rs`).
    guest: Option<GuestImports>,
}

fn nothing() -> Work {
    Work::Known(Vec::new())
}

/// The groups (or threads) of an indirect dispatch, from guest memory.
pub(super) fn groups_at(outside: Outside<'_>, at: u64) -> Result<[u32; 3], Error> {
    let mut bytes = [0; 12];
    outside.memory.read(at, &mut bytes)?;
    let words = pm4::words(&bytes)?;
    Ok([words[0], words[1], words[2]])
}

/// Runs one dispatch of `size` (groups, or threads when the initiator says so).
pub(super) fn run(
    outside: Outside<'_>,
    state: &State,
    size: [u32; 3],
    initiator: u32,
) -> Result<(), Error> {
    let mut inner = outside
        .dispatches
        .0
        .lock()
        .map_err(|_| Error::Driver(format!("{HOST}: the dispatches' lock is poisoned")))?;
    let Inner {
        modules,
        compute,
        guest: imported,
    } = &mut *inner;
    let read_dword = |address: u64| {
        let mut bytes = [0; 4];
        outside.memory.read(address, &mut bytes).ok()?;
        Some(u32::from_le_bytes(bytes))
    };
    let mut read = read_dword;
    // Its T#s may be drawn targets, bound as the device's images (`dispatch_targets.rs`).
    let drawn = match outside.source {
        Some(source) => source.host()?.renderer()?.drawn().reading(outside.memory),
        None => Drawn::default().reading(outside.memory),
    };
    // The module for float texels names the images; one for their T#s' integers if any.
    let (module, user_data) = modules.get(state, (initiator, &[]), outside.memory)?;
    let numbers = images::texel_numbers((module, &drawn), &user_data, &mut read)?;
    let (module, user_data) = modules.get(state, (initiator, &numbers), outside.memory)?;
    let first_group = match initiator & FORCE_START_AT_000 {
        0 => [0, 1, 2].map(|axis| state.shader(START + axis)),
        _ => [0; 3],
    };
    if first_group != [0; 3] {
        return Err(refused(&format!("starts at group {first_group:?}")));
    }
    if size.contains(&0) {
        return Ok(());
    }
    let size = match initiator & USE_THREAD_DIMENSIONS {
        0 => DispatchSize::Groups(size),
        _ => DispatchSize::Threads(size),
    };
    let name = named(state);
    let shader = |error: shader::Error| refused(&format!("{name} isn't run: {error}"));
    let mut bindings = module
        .buffer_memory(&user_data, &mut read)
        .map_err(shader)?;
    let bound = (module, name.as_str(), &drawn);
    let (textures, arrays) = images::bind(bound, &user_data, &mut read, &mut bindings)?;
    let others = OtherWork {
        same_queue: nothing(),
        other_queues: nothing(),
        gpu_copies: nothing(),
        cpu: nothing(),
    };
    let dispatch = DispatchMemory {
        first_group,
        size,
        user_data: &user_data,
        bindings: &bindings,
        others: &others,
    };
    let given = (name.as_str(), &textures[..], &user_data[..]);
    let checked =
        (module.check(&dispatch, &mut read)).map_err(|it| program::unchecked(it, given))?;
    let accesses = module.accesses().iter().filter(|access| access.stores);
    let stored: Vec<u32> = accesses.map(|access| access.binding).collect();
    if stored.is_empty() {
        return Ok(());
    }
    let source = outside
        .source
        .ok_or_else(|| refused("has no device to run on"))?;
    let compute = match compute {
        Some(compute) => compute,
        empty => {
            let context = source.host()?.lock()?.context().clone();
            empty.insert(Compute::create(context)?)
        }
    };
    let by_address = guest::prepare(module, outside, imported)?;
    // A fast clear's keys are opened to it (`keys.rs`); all else is checked as before.
    let filled = keys::filled(module, &bindings, outside)?;
    let (host, guest) = (outside.source, outside.guest);
    let check = |address, bytes| keys::check(&filled, (host, guest), address, bytes);
    let memory = Checked::new(guest, &check);
    checked
        .run(|inputs| {
            let samplers = dispatch_samplers(&inputs.samplers)?;
            let mut execute = |bindings: &[_], memories: &[_]| {
                if textures.is_empty() && arrays.is_empty() && samplers.is_empty() {
                    return compute.run(inputs.spirv, bindings, memories, inputs.groups);
                }
                let run = DispatchRun {
                    spirv: inputs.spirv,
                    bindings,
                    memories,
                    groups: inputs.groups,
                    samplers: &samplers,
                    arrays: &arrays,
                };
                let mut renderer = timed(Phase::Waits, || source.host()?.renderer())?;
                renderer.dispatch_gfx10(compute, run, &textures, outside.guest)
            };
            let Some((binding, sections, imports)) = by_address else {
                return device::run(execute, &memory, inputs, &stored);
            };
            let mut reads = guest_rounds::Guest {
                imports,
                sections,
                binding,
                stored: guest::stored(inputs, &stored),
                check: &check,
            };
            let rounds =
                |bindings: &[_], memories: &[_]| reads.run(&mut execute, bindings, memories);
            device::run(rounds, &memory, inputs, &stored)
        })
        .map_err(|error| match error {
            Error::Guest(reason) => {
                Error::Guest(format!("the dispatch's program {name}: {reason}"))
            }
            other => other,
        })?;
    keys::apply(&filled, outside)
}
