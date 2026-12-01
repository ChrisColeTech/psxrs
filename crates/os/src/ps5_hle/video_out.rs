//! `sceVideoOutSetBufferAttribute2(attribute, format, tiling, width, height, option, dcc
//! control, dcc clear colour)`: fills the PS5's 80-byte display-buffer attribute (the last two
//! arguments are on the stack): tiling at 4, width at 12, height at 16, option at 24, the 64-bit
//! pixel format at 32, the clear colour at 40, the DCC control at 48, zero elsewhere. A null
//! attribute is the address error.
//! reference-matched: rps5e `ps5hle/videoout/exports.rs:1149-1188`.

use std::sync::Arc;

use crate::video_out_constants::{INVALID_ADDRESS, LIBRARY};
use crate::{Args, Registry, RegistryError, Value};

const BYTES: usize = 0x50;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBRARY,
        "PjS5uASwcV8",
        "sceVideoOutSetBufferAttribute2",
        8,
        Arc::new(|args| set_attribute(args).map(Value::Integer)),
    )
}

fn set_attribute(args: &dyn Args) -> Result<u64, RegistryError> {
    let value = |index| args.integer(index).unwrap_or(0);
    let stack = |index| args.stack(index).unwrap_or(0);
    if value(0) == 0 {
        return Ok(INVALID_ADDRESS);
    }
    let mut bytes = [0u8; BYTES];
    for (offset, word) in [
        (4, value(2)),
        (12, value(3)),
        (16, value(4)),
        (48, stack(0)),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&(word as u32).to_le_bytes());
    }
    for (offset, word) in [(24, value(5)), (32, value(1)), (40, stack(1))] {
        bytes[offset..offset + 8].copy_from_slice(&word.to_le_bytes());
    }
    args.write_memory(value(0), &bytes)?;
    Ok(0)
}
