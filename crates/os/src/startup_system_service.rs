use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const PARAMETER: u64 = 0x80a1_0003;
const ENGLISH_US: u32 = 1;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libSceSystemService",
        "fZo48un7LK4",
        "sceSystemServiceParamGetInt",
        2,
        Arc::new(|args| {
            let id = args.integer(0).unwrap_or(u64::MAX);
            let output = args.integer(1).unwrap_or(0);
            if output == 0 || !matches!(id, 1 | 400) {
                return Ok(Value::Integer(PARAMETER));
            }
            if args
                .write_memory(output, &ENGLISH_US.to_le_bytes())
                .is_err()
            {
                return Ok(Value::Integer(PARAMETER));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        "libSceSystemService",
        "SsC-m-S9JTA",
        "sceSystemServiceParamGetString",
        3,
        Arc::new(|_| {
            Err(RegistryError::new(
                "Unimplemented",
                "libSceSystemService:SsC-m-S9JTA:sceSystemServiceParamGetString",
                "PS4 success bytes and output contract are not console-sourced",
            ))
        }),
    )
}
