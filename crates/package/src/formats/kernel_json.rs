//! The `kernel` object of a PS5 `param.json`: the process's memory parameters. Only
//! `flexibleMemorySize` (bytes) is read; a title without the key gets the console's default.

use serde_json::Value;

use crate::model::error::{Error, Reason};

/// `kernel.flexibleMemorySize`, when the title sets it. A value that is not a whole number of
/// 16 KiB pages, or not a number at all, is an error naming the field.
pub fn flexible_memory_size(file: &str, bytes: &[u8]) -> Result<Option<u64>, Error> {
    let bad = |field: &str| Error::new(file, 0, field, Reason::FieldOutOfRange);
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::new(file, 0, "JSON", Reason::NotASource))?;
    let Some(size) = value
        .get("kernel")
        .and_then(|kernel| kernel.get("flexibleMemorySize"))
    else {
        return Ok(None);
    };
    let size = size
        .as_u64()
        .filter(|size| *size != 0 && size.is_multiple_of(crate::constants::memory::KERNEL_PAGE))
        .ok_or_else(|| bad("kernel.flexibleMemorySize"))?;
    Ok(Some(size))
}
