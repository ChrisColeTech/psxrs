use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const INVALID_ARGUMENT: u64 = 0x8055_0003;
const FAULT: u64 = 0x8002_000e;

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
    )
}
