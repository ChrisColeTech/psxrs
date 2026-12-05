//! AMPR command buffer objects (`SceAmprCommandBuffer`) and the commands recorded in them.
//!
//! The guest object: `+0x00` u32 type, `+0x04` u32 write offset, `+0x08` u32 command count,
//! `+0x0c` u32 buffer size, `+0x10` u64 command memory (from `SetBuffer`), and in an APR buffer
//! `+0x18` and `+0x20` its map and gather/scatter state. Every command reserves the size the
//! console's writer gives its record, zero-filled (a read record has its opcode in byte 0), and
//! advances the offset and the count: a title sizes its command memory by those sizes and stops
//! when a record does not fit. What a command does is kept here, by object, with the command
//! memory's address as a second name for it (AMM submissions name the memory).
//! reference-matched: rps5e `ps5hle/ampr/command_buffer.rs:5-46,330-470` (layout, records).

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, MutexGuard};

pub(super) use super::amm_records::AmmKind;
use crate::{Args, RegistryError};

pub(super) const OFFSET: u64 = 0x04;
pub(super) const COUNT: u64 = 0x08;
pub(super) const SIZE: u64 = 0x0c;
pub(super) const DATA: u64 = 0x10;
pub(super) const HEADER_BYTES: usize = 0x18;
pub(super) const APR_MAP: u64 = 0x18;
pub(super) const APR_GATHER: u64 = 0x20;

/// What a recorded command does when its submission runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    ReadFile {
        file: u32,
        destination: u64,
        size: u64,
        offset: u64,
    },
    /// Stores a u64.
    WriteAddress {
        address: u64,
        value: u64,
    },
    WriteCounter {
        index: u8,
        value: u32,
    },
    /// Holds its queue until the u64 at `source` (or counter `source`) compares true.
    Wait {
        source: u64,
        value: u64,
        compare: u8,
        counter: bool,
    },
    /// An AMM mapping command (`amm_pool.rs` runs it); `protection` is the AMM's bits.
    Amm {
        kind: AmmKind,
        address: u64,
        size: u64,
        protection: u32,
    },
}

#[derive(Clone, Debug, Default)]
pub(super) struct State {
    pub(super) buffer: u64,
    pub(super) size: u64,
    pub(super) offset: u64,
    /// Record offset and command, in the order written.
    pub(super) commands: Vec<(u64, Command)>,
}

#[derive(Default)]
struct Inner {
    states: HashMap<u64, State>,
    /// Command memory to the object that owns it.
    aliases: HashMap<u64, u64>,
}

#[derive(Clone, Default)]
pub(super) struct Buffers(Arc<Mutex<Inner>>);

impl Buffers {
    fn lock(&self) -> Result<MutexGuard<'_, Inner>, RegistryError> {
        (self.0.lock()).map_err(|_| RegistryError::new("libSceAmpr", "buffers", "lock poisoned"))
    }

    /// Zeroes the object's header and forgets its commands.
    pub(super) fn initialize(&self, args: &dyn Args, object: u64) -> Result<(), RegistryError> {
        args.write_memory(object, &[0; HEADER_BYTES])?;
        self.erase(object)
    }

    pub(super) fn erase(&self, object: u64) -> Result<(), RegistryError> {
        let mut inner = self.lock()?;
        inner.states.remove(&object);
        inner
            .aliases
            .retain(|memory, owner| *memory != object && *owner != object);
        Ok(())
    }

    /// Points the object at `buffer` (`size` bytes), with no commands, offset and count 0.
    pub(super) fn point(&self, args: &dyn Args, object: u64, (buffer, size): (u64, u64)) -> Done {
        args.write_memory(object + DATA, &buffer.to_le_bytes())?;
        args.write_memory(object + SIZE, &(size as u32).to_le_bytes())?;
        args.write_memory(object + OFFSET, &[0; 8])?;
        let mut inner = self.lock()?;
        let state = State {
            buffer,
            size,
            ..State::default()
        };
        inner.states.insert(object, state);
        inner.aliases.retain(|_, owner| *owner != object);
        if buffer != 0 && buffer != object {
            inner.aliases.insert(buffer, object);
        }
        Ok(())
    }

    /// Reserves a zeroed record of `size` bytes (its first byte `opcode`) and keeps `command`;
    /// false when the record does not fit or the object has no command memory.
    pub(super) fn append(
        &self,
        args: &dyn Args,
        object: u64,
        (size, opcode): (u64, u8),
        command: Option<Command>,
    ) -> Result<bool, RegistryError> {
        let mut inner = self.lock()?;
        let state = match inner.states.entry(object) {
            Entry::Occupied(state) => state.into_mut(),
            Entry::Vacant(empty) => empty.insert(guest_state(args, object)?),
        };
        let at = state.offset;
        if size == 0 || state.buffer == 0 || size > state.size || at > state.size - size {
            return Ok(false);
        }
        let mut record = vec![0u8; size as usize];
        if let Some(first) = record.first_mut() {
            *first = opcode;
        }
        args.write_memory(state.buffer + at, &record)?;
        state.offset += size;
        if let Some(command) = command {
            state.commands.push((at, command));
        }
        let count = read_u32(args, object + COUNT)?.wrapping_add(1);
        args.write_memory(object + OFFSET, &(state.offset as u32).to_le_bytes())?;
        args.write_memory(object + COUNT, &count.to_le_bytes())?;
        Ok(true)
    }

    /// The object's state as a submission takes it: its own if it has commands, else the one
    /// whose command memory `object` is, else its own, else read from its header.
    pub(super) fn snapshot(&self, args: &dyn Args, object: u64) -> Result<State, RegistryError> {
        let mut inner = self.lock()?;
        let owned = inner.states.get(&object).filter(|s| !s.commands.is_empty());
        let aliased = inner.aliases.get(&object).and_then(|o| inner.states.get(o));
        if let Some(state) = owned.or(aliased).or(inner.states.get(&object)) {
            return Ok(state.clone());
        }
        let state = guest_state(args, object)?;
        inner.states.insert(object, state.clone());
        Ok(state)
    }
}

pub(super) type Done = Result<(), RegistryError>;

fn guest_state(args: &dyn Args, object: u64) -> Result<State, RegistryError> {
    let mut data = [0u8; 8];
    args.read_memory(object + DATA, &mut data)?;
    Ok(State {
        buffer: u64::from_le_bytes(data),
        size: u64::from(read_u32(args, object + SIZE)?),
        offset: u64::from(read_u32(args, object + OFFSET)?),
        commands: Vec::new(),
    })
}

pub(super) fn read_u32(args: &dyn Args, address: u64) -> Result<u32, RegistryError> {
    let mut bytes = [0u8; 4];
    args.read_memory(address, &mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

pub(super) fn read_u64(args: &dyn Args, address: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0u8; 8];
    args.read_memory(address, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}
