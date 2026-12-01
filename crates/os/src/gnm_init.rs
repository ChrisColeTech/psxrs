//! libSceGnmDriver's state-initialisation writers. Each fills a reservation of 0x100 words in
//! the title's command buffer and answers the number of words it used, or 0 when the
//! reservation has the wrong size (nothing is written then).
//! `sceGnmDrawInitDefaultHardwareState350(buffer, words)`: the context clear, the SDK 3.50
//! hardware defaults, and a filler over the rest; needs at least 0x100 words.
//! `sceGnmDrawInitToDefaultContextState400(buffer, words)`: the SDK 4.00 context defaults ending
//! in a filler header over the rest; the size must be exactly 0x100 words.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:710-744` and `:762-781` (base
//! console branches), with the word runs in `data/gnm_sequences.tsv`.

use std::sync::Arc;

use crate::gnm_packets::{NOP, filler, header, sequence, write};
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
    )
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
