use crate::layout::{LaidOutModule, SegmentImage};
use crate::{ModuleInput, RelinkError, rewrite_record};

const THUNK_BYTES_PER_PATCH: usize = 256;

pub(crate) fn reserve(input: &ModuleInput, output: &mut LaidOutModule) -> Result<(), RelinkError> {
    let records = rewrite_record::collect(input)?;
    if records.is_empty() {
        return Ok(());
    }
    let capacity = records
        .len()
        .checked_mul(THUNK_BYTES_PER_PATCH)
        .and_then(|value| value.checked_add(8))
        .ok_or_else(|| RelinkError::new(&input.path, 0, "thunk reserve", "size overflow"))?;
    let end = output
        .segments
        .iter()
        .map(|segment| segment.mapped_address + segment.bytes.len() as u64)
        .max()
        .ok_or_else(|| RelinkError::new(&input.path, 0, "thunk reserve", "no segment"))?;
    let address = end
        .checked_add(0xfff)
        .map(|value| value & !0xfff)
        .ok_or_else(|| RelinkError::new(&input.path, end, "thunk reserve", "address overflow"))?;
    output.segments.push(SegmentImage {
        guest_address: address - (output.base - output.original_base),
        mapped_address: address,
        flags: crate::constants::THUNK_SEGMENT_FLAGS,
        file_size: 0,
        patch_ranges: Vec::new(),
        append_cursor: Some(0),
        bytes: vec![0; capacity],
    });
    Ok(())
}
