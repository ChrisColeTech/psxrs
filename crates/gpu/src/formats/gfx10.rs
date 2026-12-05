//! gfx10 command packets. One packet at a word offset becomes a `Command`, and every field of it
//! is checked. **Anything not known here is an error that names it**, including every `NOP`
//! subtype: on this console some of them are flips and waits, which the hardware would skip.
//! A plain `NOP` is padding unless it starts with a marker word.
//!
//! The executor and the report of a refused submit both read packets with this.
//! reference-matched: rps5e `ps5hle/agc/pm4/interp.rs`, AnyPS5 `Execution/src/Pm4.cpp`
//! (`Validate`). Where one refuses what the other takes, it is refused here. `memory.rs` has the
//! packets that wait for or write memory, `flow.rs` the ones that move the parser, and
//! `draws.rs` the draws and dispatches beyond the first frame's.

mod draws;
mod flow;
mod memory;

use crate::constants::gfx10::*;
use crate::model::gfx10::{Bank, Command, ContextOperation, DrawSource};

fn wide(low: u32, high: u32) -> u64 {
    u64::from(low) | u64::from(high) << 32
}

/// The packet at `offset` and its length in words, or the reason it is refused.
pub fn decode(words: &[u32], offset: usize) -> Result<(Command<'_>, usize), String> {
    let Some(&header) = words.get(offset) else {
        return Err("there is no packet there".to_owned());
    };
    let one_word_nop = header & 0x3fff_ff00 == 0x3fff_1000;
    match header >> 30 {
        2 => return Ok((Command::Nothing, 1)),
        3 if one_word_nop && header & 0xff == 0 => return Ok((Command::Nothing, 1)),
        3 if one_word_nop => return Err(format!("a one-word NOP with header {header:#010x}")),
        3 => {}
        kind => return Err(format!("header {header:#010x} is a type {kind} packet")),
    }
    let length = (header >> 16 & 0x3fff) as usize + 2;
    let body = words.get(offset + 1..offset + length).ok_or_else(|| {
        let have = words.len() - offset;
        format!("the packet (header {header:#010x}) needs {length} words, {have} are left")
    })?;
    command(header, body).map(|command| (command, length))
}

fn command(header: u32, body: &[u32]) -> Result<Command<'_>, String> {
    let (opcode, flags) = (header >> 8 & 0xff, header & 0xff);
    let odd = || Err(format!("opcode {opcode:#04x} with words {body:x?}"));
    if opcode == NOP {
        return nop(flags, body);
    }
    if opcode == SET_USER_CONFIG && body[0] == NOTE {
        return note(flags, body);
    }
    if let Some(known) = draws::command(opcode, flags, body) {
        return known;
    }
    if flags != 0 {
        return Err(format!("opcode {opcode:#04x} with header flags {flags:#x}"));
    }
    let bank = match opcode {
        SET_CONTEXT | CONTEXT_TABLE => Bank::Context,
        SET_SHADER | SHADER_TABLE => Bank::Shader,
        _ => Bank::UserConfig,
    };
    Ok(match (opcode, body) {
        // State 0 clears the context in both references; they differ on the others.
        (CLEAR_STATE, [0]) => Command::ContextState(ContextOperation::Clear),
        (CONTEXT_TABLE | SHADER_TABLE | USER_CONFIG_TABLE, &[low, high, PAIRS, count])
            if low & 3 == 0 && count <= 0x3fff =>
        {
            let address = wide(low, high);
            Command::Table {
                bank,
                address,
                count,
            }
        }
        (SET_CONTEXT | SET_SHADER | SET_USER_CONFIG, [first, values @ ..])
            if *first <= 0xffff && !values.is_empty() =>
        {
            let first = *first;
            Command::Registers {
                bank,
                first,
                values,
            }
        }
        (SET_USER_CONFIG_INDEX, [INDEX_TYPE_WRITE, values @ ..]) if values.len() == 1 => {
            let first = INDEX_TYPE_WRITE & !SELECTOR;
            Command::Registers {
                bank,
                first,
                values,
            }
        }
        (INDEX_BASE, &[low, high]) if low & 1 == 0 && high <= 0xffff => {
            Command::IndexBase(wide(low, high))
        }
        (NUM_INSTANCES, &[count]) => Command::Instances(count),
        (DRAW_INDEX_AUTO, &[count, initiator]) if initiator & !0x20 == 2 => Command::Draw {
            source: DrawSource::Generated,
            count,
            initiator,
        },
        (DRAW_INDEX_OFFSET, &[most, first, count, initiator])
            if count <= most && initiator & !0x20 == 0 =>
        {
            let source = DrawSource::Indexed { first };
            Command::Draw {
                source,
                count,
                initiator,
            }
        }
        (EVENT_WRITE, [0x407 | 0x40f | 0x410]) => Command::Ordering,
        (EVENT_WRITE, [event]) if CACHE_FLUSH_EVENTS.contains(event) => Command::Ordering,
        // The parser waits for the engine: packets already run one at a time, in order.
        (PFP_SYNC_ME, [0]) => Command::Ordering,
        (ACQUIRE, body) => memory::acquire(body)?,
        (RELEASE, body) => memory::release(body)?,
        (WRITE_DATA, body) => memory::write(body)?,
        (DMA_DATA, body) => memory::dma(body)?,
        (WAIT, body) => memory::wait(body, false)?,
        (WAIT_WIDE, body) => memory::wait(body, true)?,
        (INDIRECT_BUFFER, body) => flow::jump(body)?,
        (COND_EXEC, body) => flow::skip(body)?,
        (REWIND, body) => flow::rewind(body)?,
        _ => return odd(),
    })
}

/// The library's notes around a wait: its begin has the address's high bits and its low word.
/// The graphics queue's have the flag; the compute queue's have none.
fn note(flags: u32, body: &[u32]) -> Result<Command<'_>, String> {
    let known = match body {
        [_, begin, _] => NOTE_BEGIN.contains(&(begin & 0xffff_0000)),
        [_, end] => *end == NOTE_END,
        _ => false,
    };
    if known && (flags == NOTE_FLAG || flags == 0) {
        return Ok(Command::Nothing);
    }
    Err(format!(
        "a driver note {body:x?} with header flags {flags:#x}"
    ))
}

fn nop(flags: u32, body: &[u32]) -> Result<Command<'_>, String> {
    let subtype = flags >> 2;
    let words = || format!("NOP subtype {subtype:#04x} with words {body:x?}");
    if flags & 3 != 0 {
        return Err(format!("a NOP with header flags {flags:#x}"));
    }
    match (subtype, body) {
        (PLAIN, [first, ..]) if first & 0xffff_0000 == MARKER => {
            Err(format!("a marker NOP ({first:#010x})"))
        }
        (PLAIN, _) => Ok(Command::Nothing),
        (WAIT_SAFE, &[port, buffer, 0]) => Ok(Command::WaitSafe { port, buffer }),
        (FLIP, &[port, buffer, mode, low, high]) => Ok(Command::Flip {
            port,
            buffer,
            mode,
            argument: wide(low, high) as i64,
        }),
        (CONTEXT_STATE, [operation, rest @ ..])
            if matches!(rest.len(), 1 | 3) && rest.iter().all(|word| *word == 0) =>
        {
            let operation = match operation {
                0 => ContextOperation::Clear,
                1 => ContextOperation::Push,
                2 => ContextOperation::Pop,
                3 => ContextOperation::PushClear,
                _ => return Err(words()),
            };
            Ok(Command::ContextState(operation))
        }
        (WAIT_SAFE | FLIP | CONTEXT_STATE, _) => Err(words()),
        _ => Err(format!(
            "unknown NOP subtype {subtype:#04x} with words {body:x?}"
        )),
    }
}
