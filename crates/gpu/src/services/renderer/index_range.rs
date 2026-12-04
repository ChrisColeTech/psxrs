//! An indexed draw's least and greatest index, which bound the vertex records its streams copy.

use ash::vk;

/// The least and greatest of little-endian indices, in one pass over whole indices (a trailing
/// part of one is not an index); `None` when there are none. It used to take two passes, each
/// folding every byte (BATCH.md, W-BATCH CPU).
pub(in crate::services::renderer) fn index_range(
    bytes: &[u8],
    kind: vk::IndexType,
) -> Option<(u32, u32)> {
    let ends = |(least, most): (u32, u32), value: u32| (least.min(value), most.max(value));
    let start = (u32::MAX, 0);
    let (least, most) = match kind {
        vk::IndexType::UINT32 => {
            let words = bytes.as_chunks::<4>().0.iter();
            words
                .map(|word| u32::from_le_bytes(*word))
                .fold(start, ends)
        }
        _ => {
            let halves = bytes.as_chunks::<2>().0.iter();
            let halves = halves.map(|half| u32::from(u16::from_le_bytes(*half)));
            halves.fold(start, ends)
        }
    };
    (least <= most).then_some((least, most))
}

#[cfg(test)]
#[path = "tests/index_range.rs"]
mod tests;
