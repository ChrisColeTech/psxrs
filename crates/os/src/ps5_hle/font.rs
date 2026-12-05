//! The two libSceFont calls GTA VI imports, without any call that opens a font or lays out
//! text:
//!
//! - `sceFontCloseFont(handle)`: no font is ever open (no open call is served), so every handle
//!   is INVALID_FONT_HANDLE.
//! - `sceFontCharacterGetBidiLevel(const SceFontTextCharacter *, int *level)`: the character's
//!   bidirectional level, bits 24-31 of its flags word (at `+0x38`), written to `level`. A null
//!   character or output is INVALID_PARAMETER.
//!
//! reference-matched (both agree): AnyPS5 `libSceFont/src/Text.cpp:160-162,559-563`,
//! `include/FontTypes.hpp:225-240` (the character's layout), `src/Open.cpp:499-502`; rps5e
//! `font/text.rs:52,1063-1072`, `font/mod.rs:39-42,777-788` (the codes).

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const LIB: &str = "libSceFont";
const INVALID_PARAMETER: u64 = 0x8046_0002;
const INVALID_FONT_HANDLE: u64 = 0x8046_0005;
const FLAGS: u64 = 0x38;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIB,
        "vzHs3C8lWJk",
        "sceFontCloseFont",
        1,
        Arc::new(|_| Ok(Value::Integer(INVALID_FONT_HANDLE))),
    )?;
    registry.register_with_arity(
        LIB,
        "6DFUkCwQLa8",
        "sceFontCharacterGetBidiLevel",
        2,
        Arc::new(|args| {
            let (character, level) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            if character == 0 || level == 0 {
                return Ok(Value::Integer(INVALID_PARAMETER));
            }
            let mut flags = [0u8; 8];
            args.read_memory(character + FLAGS, &mut flags)?;
            let bidi = (u64::from_le_bytes(flags) >> 24) as u8;
            args.write_memory(level, &u32::from(bidi).to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}
