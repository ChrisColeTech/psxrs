use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const INVALID_ARGUMENT: u64 = 0x8055_0003;
const FAULT: u64 = 0x8002_000e;
const INVALID_SIZE: u64 = 0x8055_0011;
/// `SceNpContentRestriction`: size (u64), default age (i8), 3 padding bytes, count (i32), table.
const RESTRICTION_SIZE: usize = 24;
const MAX_AGE_RESTRICTIONS: i32 = 0x100;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libSceNpManager",
        "Ec63y59l9tw",
        "sceNpSetNpTitleId",
        2,
        Arc::new(|args| {
            let title = args.integer(0).unwrap_or(0);
            let secret = args.integer(1).unwrap_or(0);
            if title == 0 || secret == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let mut title_bytes = [0; 16];
            let mut secret_bytes = [0; 128];
            if args.read_memory(title, &mut title_bytes).is_err()
                || args.read_memory(secret, &mut secret_bytes).is_err()
            {
                return Ok(Value::Integer(FAULT));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    // `sceNpSetContentRestriction(restriction)`: the 24-byte structure is checked (its size
    // field, a default age that is not negative, at most 0x100 per-country ages, and a table
    // when there are any) and accepted; no parental control acts on it here.
    // reference-matched: AnyPS5-ps4 `core/libs/prx/libSceNpManager/Export.cpp:12,17,875-889`.
    registry.register_with_arity(
        "libSceNpManager",
        "A2CQ3kgSopQ",
        "sceNpSetContentRestriction",
        1,
        Arc::new(|args| {
            let restriction = args.integer(0).unwrap_or(0);
            if restriction == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let mut fields = [0u8; RESTRICTION_SIZE];
            args.read_memory(restriction, &mut fields)?;
            let word =
                |at: usize| u64::from_le_bytes(fields[at..at + 8].try_into().unwrap_or([0; 8]));
            if word(0) != RESTRICTION_SIZE as u64 {
                return Ok(Value::Integer(INVALID_SIZE));
            }
            let default_age = fields[8] as i8;
            let count = (word(8) >> 32) as u32 as i32;
            let invalid =
                default_age < 0 || count > MAX_AGE_RESTRICTIONS || (count > 0 && word(16) == 0);
            Ok(Value::Integer(if invalid { INVALID_ARGUMENT } else { 0 }))
        }),
    )
}
