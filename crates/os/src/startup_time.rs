use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const REALTIME_IDS: &[u64] = &[0, 9, 10, 13];
const MONOTONIC_IDS: &[u64] = &[4, 5, 7, 8, 11, 12];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libkernel",
        "QBi7HCK03hw",
        "sceKernelClockGettime",
        2,
        Arc::new(|args| {
            let id = args.integer(0).unwrap_or(u64::MAX);
            let output = args.integer(1).unwrap_or(0);
            let Some(value) = clock_value(id)? else {
                return Ok(Value::Integer(INVALID));
            };
            if output == 0 {
                return Ok(Value::Integer(FAULT));
            }
            let mut bytes = [0; 16];
            bytes[..8].copy_from_slice(&value.as_secs().to_le_bytes());
            bytes[8..].copy_from_slice(&u64::from(value.subsec_nanos()).to_le_bytes());
            if args.write_memory(output, &bytes).is_err() {
                return Ok(Value::Integer(FAULT));
            }
            Ok(Value::Integer(0))
        }),
    )
}

fn clock_value(id: u64) -> Result<Option<Duration>, RegistryError> {
    if REALTIME_IDS.contains(&id) {
        let value = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| {
            RegistryError::new(
                "sceKernelClockGettime",
                "realtime",
                "host time predates epoch",
            )
        })?;
        return Ok(Some(if id == 13 {
            Duration::from_secs(value.as_secs())
        } else {
            value
        }));
    }
    if MONOTONIC_IDS.contains(&id) {
        static START: OnceLock<Instant> = OnceLock::new();
        return Ok(Some(START.get_or_init(Instant::now).elapsed()));
    }
    Ok(None)
}
