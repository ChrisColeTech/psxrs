//! `sceVideoOutSubmitChangeBufferAttribute2(handle, set, attribute *, option *)`: gives a
//! registered set of PS5 display buffers a new attribute (the 80-byte one
//! `sceVideoOutSetBufferAttribute2` fills), for the flips after it.
//!
//! The checks, in order: the open port (INVALID_HANDLE), the attribute's address
//! (INVALID_OPTION when null), the set in 0..4 (INVALID_INDEX), no option (INVALID_OPTION),
//! a registered set (INVALID_INDEX); then the attribute is read and must be one the port takes
//! (`display_buffers.rs`, which refuses any other by name).
//!
//! **Implemented for an unchanged attribute** (0, nothing to do). A real change (a new size or
//! format) changes what the host presents from those buffers, which is the present path's
//! (the picture track's); it stops by name with the old and new attribute.
//!
//! reference-matched: rps5e `videoout/exports.rs:1190-1222` (the checks, their order and
//! codes), AnyPS5 `libSceVideoOut/tests/Flip.cpp:518-536` (INVALID_INDEX for an unregistered or
//! out-of-range set, the option refused before the registration check, a closed handle).

use std::sync::Arc;

use super::display_buffers::{ATTRIBUTE_WORDS, INVALID_OPTION, group};
use crate::video_out_constants::*;
use crate::video_out_port::{State, is_port};
use crate::{Args, Registry, RegistryError, Value};

const NAME: &str = "sceVideoOutSubmitChangeBufferAttribute2";

pub(super) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    let service = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "HuViW4HnrOw",
        NAME,
        4,
        Arc::new(move |args| change(args, &service).map(Value::Integer)),
    )
}

fn change(args: &dyn Args, service: &State) -> Result<u64, RegistryError> {
    let value = |index| args.integer(index).unwrap_or(0);
    let (set, attribute, option) = (value(1) as i32, value(2), value(3));
    let port = service.port()?;
    if !is_port(args, 0) || !port.open {
        return Ok(INVALID_HANDLE);
    }
    if attribute == 0 {
        return Ok(INVALID_OPTION);
    }
    if !(0..GROUPS as i32).contains(&set) {
        return Ok(INVALID_INDEX);
    }
    if option != 0 {
        return Ok(INVALID_OPTION);
    }
    let Some(current) = port.groups[set as usize] else {
        return Ok(INVALID_INDEX);
    };
    let words = crate::gnm_packets::read(args, attribute, ATTRIBUTE_WORDS)?;
    let wanted = group(&words)
        .map_err(|error| RegistryError::new("Unimplemented", NAME, error.to_string()))?;
    if wanted == current {
        return Ok(0);
    }
    let detail = format!(
        "set {set} from {current:?} to {wanted:?}: what the host presents would change \
         (the present path's)"
    );
    Err(RegistryError::new("Unimplemented", NAME, detail))
}
