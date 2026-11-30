use crate::RelinkError;
use crate::layout::LaidOutModule;

pub(crate) fn end(output: &LaidOutModule) -> Result<u64, RelinkError> {
    output
        .segments
        .iter()
        .find_map(|segment| {
            segment
                .append_cursor
                .map(|cursor| segment.mapped_address + cursor as u64)
        })
        .ok_or_else(|| RelinkError::new(&output.path, 0, "rewrite thunk", "no thunk segment"))
}

pub(crate) fn append(output: &mut LaidOutModule, bytes: &[u8]) -> Result<u64, RelinkError> {
    let segment = output
        .segments
        .iter_mut()
        .find(|segment| segment.append_cursor.is_some())
        .ok_or_else(|| RelinkError::new(&output.path, 0, "rewrite thunk", "no thunk segment"))?;
    let start = segment.append_cursor.unwrap_or(0);
    let end = start
        .checked_add(bytes.len())
        .filter(|end| *end <= segment.bytes.len())
        .ok_or_else(|| {
            RelinkError::new(
                &output.path,
                segment.mapped_address,
                "rewrite thunk",
                "reserve exhausted",
            )
        })?;
    let address = segment.mapped_address + start as u64;
    segment.bytes[start..end].copy_from_slice(bytes);
    segment.patch_ranges.push((start, end));
    segment.append_cursor = Some(end);
    Ok(address)
}
