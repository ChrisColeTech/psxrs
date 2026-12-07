//! Draws whose index address or arguments are not in the state, and dispatches.
//!
//! - A **listed** draw (`DRAW_INDEX_2`) is an indexed draw from its own address; the index
//!   base is as it was afterwards.
//! - An **indirect** draw reads its arguments when it runs, at its offset from the draw base:
//!   the count, the instances, then the first index and base vertex (indexed) or the first
//!   vertex, and the first instance. The base (or first) vertex and the first instance go to
//!   the shader registers the packet names, where the program reads them, and stay there, as
//!   the hardware's own writes do; the draw index (indexed, when asked for) is 0. A value
//!   that is not 0 with no register to go to stops by name. The instances count for this draw
//!   only. No count or no instances draws nothing.
//! - A **dispatch** runs on the device (`dispatch`); an indirect one reads its groups when it
//!   runs, at its offset from the dispatch base (graphics) or at its address (compute).
//!
//! Each reads guest memory through the queue's checked view. reference-matched: rps5e
//! `agc/pm4/interp.rs` (`draw_packet`, `set_base`), `agc/builders.rs:36-92`.

use super::{Outside, State, device, dispatch};
use crate::formats::pm4;
use crate::model::Error;
use crate::model::gfx10::{Bank, Command, DrawSource};

/// A register field that names no register.
const NO_REGISTER: u32 = 0x280;
const DRAW_INDEX_ENABLED: u64 = 1 << 60;

/// What indirect packets read from: the index count and the arguments' bases.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bases {
    pub index_count: Option<u32>,
    pub draws: u64,
    pub dispatches: u64,
}

impl Bases {
    pub(super) fn take(&mut self, command: &Command<'_>) {
        match *command {
            Command::IndexCount(count) => self.index_count = Some(count),
            Command::IndirectBase {
                dispatch: true,
                address,
            } => self.dispatches = address,
            Command::IndirectBase { address, .. } => self.draws = address,
            _ => {}
        }
    }
}

/// Runs a command of this file's kind; answers whether it was one.
pub(super) fn run(
    command: &Command<'_>,
    state: &mut State,
    outside: Outside<'_>,
) -> Result<bool, Error> {
    match *command {
        Command::DrawListed { address, count, .. } => {
            let kept = std::mem::replace(&mut state.index_base, address);
            let drawn = device::draw(outside, state, DrawSource::Indexed { first: 0 }, count);
            state.index_base = kept;
            drawn?;
        }
        Command::DrawIndirect {
            indexed,
            offset,
            registers,
            ..
        } => indirect(state, outside, indexed, offset, registers)?,
        Command::Dispatch { groups, initiator } => {
            dispatch::diagnostic::run(outside, state, groups, initiator)?;
        }
        Command::DispatchIndirect {
            at,
            from_base,
            initiator,
        } => {
            let at = if from_base {
                state.bases.dispatches + at
            } else {
                at
            };
            let groups = dispatch::groups_at(outside, at)?;
            dispatch::diagnostic::run(outside, state, groups, initiator)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Puts `value` in shader register `register`, or stops when it has none to go to.
fn set(state: &mut State, register: u32, value: u32, name: &str) -> Result<(), Error> {
    match register {
        NO_REGISTER if value == 0 => Ok(()),
        NO_REGISTER => Err(format!("an indirect draw with {name} {value} and no register").into()),
        _ => Ok(state.write(Bank::Shader, register, value)?),
    }
}

fn indirect(
    state: &mut State,
    outside: Outside<'_>,
    indexed: bool,
    offset: u32,
    registers: u64,
) -> Result<(), Error> {
    let address = state.bases.draws + u64::from(offset);
    let mut bytes = vec![0; if indexed { 20 } else { 16 }];
    outside.memory.read(address, &mut bytes)?;
    let words = pm4::words(&bytes)?;
    let (count, instances) = (words[0], words[1]);
    let (first, vertex, instance) = match indexed {
        true => (words[2], words[3], words[4]),
        false => (0, words[2], words[3]),
    };
    let register = |shift: u32| (registers >> shift) as u32 & 0xffff;
    set(state, register(0), vertex, "base vertex")?;
    set(state, register(32), instance, "first instance")?;
    if indexed && registers & DRAW_INDEX_ENABLED != 0 {
        state.write(Bank::Shader, register(16), 0)?;
    }
    if count == 0 || instances == 0 {
        return Ok(());
    }
    let source = match indexed {
        true => DrawSource::Indexed { first },
        false => DrawSource::Generated,
    };
    let kept = std::mem::replace(&mut state.instances, instances);
    let drawn = device::draw(outside, state, source, count);
    state.instances = kept;
    drawn
}
