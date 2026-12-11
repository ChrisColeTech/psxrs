//! libSceGnmDriver's state-initialisation writers. Each fills a reservation of 0x100 words in
//! the title's command buffer and answers the number of words it used, or 0 when the
//! reservation has the wrong size (nothing is written then).
//! `sceGnmDrawInitDefaultHardwareState350(buffer, words)`: the context clear, the SDK 3.50
//! hardware defaults, and a filler over the rest; needs at least 0x100 words.
//! `sceGnmDrawInitToDefaultContextState400(buffer, words)`: the SDK 4.00 context defaults ending
//! in a filler header over the rest; the size must be exactly 0x100 words.
//! `sceGnmDispatchInitDefaultHardwareState(buffer, words)`: the compute hardware defaults (the
//! compute thread-management masks, the resource limits and an AcquireMem) in the same 0x100-word
//! reservation, the rest a filler. All three need at least 0x100 words.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:710-744`, `:762-781` and `:442-474`
//! (base console branches), with the word runs in `data/gnm_sequences.tsv`.

use std::sync::Arc;

use crate::gnm_packets::{NOP, SET_SHADER_REGISTER, filler, header, sequence, set, write};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
/// The reservation both writers fill, in words.
const RESERVATION: u32 = 0x100;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBRARY,
        "yb2cRhagD1I",
        "sceGnmDrawInitDefaultHardwareState350",
        2,
        Arc::new(hardware_350),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "im2ZuItabu4",
        "sceGnmDrawInitToDefaultContextState400",
        2,
        Arc::new(context_400),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "nF6bFRUBRAU",
        "sceGnmDispatchInitDefaultHardwareState",
        2,
        Arc::new(dispatch_hardware),
    )
}

/// The compute shader registers `sceGnmDispatchInitDefaultHardwareState` sets: the two
/// thread-management masks and the resource limits, in write order.
const COMPUTE_REGISTERS: [(u32, u32); 3] =
    [(0x216, 0xffff_ffff), (0x217, 0xffff_ffff), (0x215, 0x170)];
/// The AcquireMem packet's opcode (a 6-word body).
const ACQUIRE_MEM: u32 = 0x58;
const ACQUIRE_MEM_BODY: [u32; 6] = [0x2800_0000, 0, 0, 0, 0, 0xa];

fn dispatch_hardware(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = arguments(args);
    if size < RESERVATION {
        return Ok(Value::Integer(0));
    }
    let mut words = Vec::new();
    for (offset, value) in COMPUTE_REGISTERS {
        words.extend(set(SET_SHADER_REGISTER, offset, &[value]));
    }
    words.push(header(ACQUIRE_MEM, ACQUIRE_MEM_BODY.len() as u32, 0));
    words.extend_from_slice(&ACQUIRE_MEM_BODY);
    let rest = RESERVATION - words.len() as u32;
    words.extend(filler(rest));
    write(args, buffer, &words)?;
    Ok(Value::Integer(u64::from(RESERVATION)))
}

fn arguments(args: &dyn Args) -> (u64, u32) {
    (
        args.integer(0).unwrap_or(0),
        args.integer(1).unwrap_or(0) as u32,
    )
}

fn hardware_350(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = arguments(args);
    if size < RESERVATION {
        return Ok(Value::Integer(0));
    }
    let mut words = sequence("clear_state")?;
    words.extend(sequence("hardware_350")?);
    let rest = RESERVATION - words.len() as u32;
    words.extend(filler(rest));
    write(args, buffer, &words)?;
    Ok(Value::Integer(u64::from(RESERVATION)))
}

fn context_400(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = arguments(args);
    if size != RESERVATION {
        return Ok(Value::Integer(0));
    }
    let mut words = sequence("context_400")?;
    let rest = RESERVATION - words.len() as u32;
    words.push(header(NOP, rest - 1, 0));
    write(args, buffer, &words)?;
    Ok(Value::Integer(u64::from(RESERVATION)))
}
