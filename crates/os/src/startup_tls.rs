use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "vNe1w4diLCs",
        "__tls_get_addr",
        Arc::new(|args| {
            let descriptor = args.integer(0).unwrap_or(0);
            let tcb = args.thread_pointer().ok_or_else(|| {
                RegistryError::new("__tls_get_addr", "thread pointer", "not initialized")
            })?;
            if descriptor == 0 {
                return Err(RegistryError::new(
                    "__tls_get_addr",
                    "descriptor",
                    "null address",
                ));
            }
            let module = read_u64(args, descriptor)?;
            let offset = read_u64(args, descriptor + 8)?;
            if module == 0 {
                let address = tcb.checked_add(offset).ok_or_else(|| {
                    RegistryError::new("__tls_get_addr", "static offset", "overflow")
                })?;
                return Ok(Value::Integer(address));
            }
            let dtv = read_u64(args, tcb + 8)?;
            let slot = module
                .checked_mul(8)
                .and_then(|index| dtv.checked_add(index))
                .ok_or_else(|| RegistryError::new("__tls_get_addr", "module", "overflow"))?;
            let block = read_u64(args, slot)?;
            if block == 0 {
                return Err(RegistryError::new(
                    "__tls_get_addr",
                    format!("module {module}"),
                    "thread has no TLS block",
                ));
            }
            let address = block
                .checked_add(offset)
                .ok_or_else(|| RegistryError::new("__tls_get_addr", "offset", "overflow"))?;
            Ok(Value::Integer(address))
        }),
    )?;
    registry.register(
        "libkernel",
        "9BcDykPmo1I",
        "__error",
        Arc::new(|args| {
            let tcb = args.thread_pointer().ok_or_else(|| {
                RegistryError::new("__error", "thread pointer", "not initialized")
            })?;
            let address = tcb
                .checked_add(0x30)
                .ok_or_else(|| RegistryError::new("__error", "errno address", "overflow"))?;
            Ok(Value::Integer(address))
        }),
    )
}

fn read_u64(args: &dyn crate::Args, address: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0; 8];
    args.read_memory(address, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}
