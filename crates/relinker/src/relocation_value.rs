use crate::{ModuleInput, RelinkError};

pub(crate) fn read(bytes: &[u8]) -> u64 {
    let mut value = [0u8; 8];
    value[..bytes.len()].copy_from_slice(bytes);
    u64::from_le_bytes(value)
}

pub(crate) fn write(
    input: &ModuleInput,
    offset: u64,
    kind: u32,
    bytes: &mut [u8],
    value: i128,
) -> Result<(), RelinkError> {
    let valid = match kind {
        2 | 11 => i32::try_from(value).is_ok(),
        10 => u32::try_from(value).is_ok(),
        18 => i64::try_from(value).is_ok(),
        _ => u64::try_from(value).is_ok(),
    };
    if !valid {
        return Err(RelinkError::new(
            &input.path,
            offset,
            "relocation value",
            "does not fit destination field",
        ));
    }
    bytes.copy_from_slice(&(value as u64).to_le_bytes()[..bytes.len()]);
    Ok(())
}
