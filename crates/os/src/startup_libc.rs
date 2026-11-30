use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const COPY_CHUNK: usize = 4096;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        "libSceLibcInternal",
        "Q3VBxCXhUHs",
        "memcpy",
        Arc::new(|args| {
            let destination = args.integer(0).unwrap_or(0);
            let source = args.integer(1).unwrap_or(0);
            let length = args.integer(2).unwrap_or(0);
            if length != 0 && (destination == 0 || source == 0) {
                return Err(RegistryError::new(
                    "memcpy",
                    "pointer",
                    "null with nonzero length",
                ));
            }
            let mut copied = 0;
            let mut buffer = [0; COPY_CHUNK];
            while copied < length {
                let size = usize::try_from((length - copied).min(COPY_CHUNK as u64))
                    .map_err(|_| RegistryError::new("memcpy", "length", "does not fit host"))?;
                let input = source
                    .checked_add(copied)
                    .ok_or_else(|| RegistryError::new("memcpy", "source", "overflow"))?;
                let output = destination
                    .checked_add(copied)
                    .ok_or_else(|| RegistryError::new("memcpy", "destination", "overflow"))?;
                args.read_memory(input, &mut buffer[..size])?;
                args.write_memory(output, &buffer[..size])?;
                copied += size as u64;
            }
            Ok(Value::Integer(destination))
        }),
    )?;
    registry.register(
        "libSceLibcInternal",
        "8zTFvBIAIN8",
        "memset",
        Arc::new(|args| {
            let destination = args.integer(0).unwrap_or(0);
            let value = args.integer(1).unwrap_or(0) as u8;
            let length = args.integer(2).unwrap_or(0);
            if length != 0 && destination == 0 {
                return Err(RegistryError::new(
                    "memset",
                    "destination",
                    "null with nonzero length",
                ));
            }
            let buffer = [value; COPY_CHUNK];
            let mut written = 0;
            while written < length {
                let size = usize::try_from((length - written).min(COPY_CHUNK as u64))
                    .map_err(|_| RegistryError::new("memset", "length", "does not fit host"))?;
                let output = destination
                    .checked_add(written)
                    .ok_or_else(|| RegistryError::new("memset", "destination", "overflow"))?;
                args.write_memory(output, &buffer[..size])?;
                written += size as u64;
            }
            Ok(Value::Integer(destination))
        }),
    )
}
