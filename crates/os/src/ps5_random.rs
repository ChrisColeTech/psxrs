//! `sceRandomGetRandomNumber(void *buffer, size_t size)`: up to 64 bytes from the system's
//! cryptographic random source. A null buffer or a size above 64 is `0x817c0016`, checked before
//! the size (a null buffer is refused even for zero bytes); zero bytes writes nothing and
//! succeeds. reference-matched: rps5e `ps5hle/misc_services.rs:18-19,35-53`.

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x817c_0016;
const FAULT: u64 = 0x8002_000e;
const MAXIMUM: u64 = 64;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libSceRandom",
        "PI7jIZj4pcE",
        "sceRandomGetRandomNumber",
        2,
        Arc::new(|args| {
            let buffer = args.integer(0).unwrap_or(0);
            let size = args.integer(1).unwrap_or(0);
            if buffer == 0 || size > MAXIMUM {
                return Ok(Value::Integer(INVALID));
            }
            if size == 0 {
                return Ok(Value::Integer(0));
            }
            let mut bytes = vec![0u8; size as usize];
            fill(&mut bytes)?;
            Ok(Value::Integer(match args.write_memory(buffer, &bytes) {
                Ok(()) => 0,
                Err(_) => FAULT,
            }))
        }),
    )
}

#[cfg(windows)]
fn fill(bytes: &mut [u8]) -> Result<(), RegistryError> {
    crate::services::platform::fill_random(bytes)
}

#[cfg(not(windows))]
fn fill(_bytes: &mut [u8]) -> Result<(), RegistryError> {
    Err(RegistryError::new(
        "sceRandomGetRandomNumber",
        "host random",
        "only the Windows random source exists",
    ))
}
