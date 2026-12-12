//! Independent reach from the materialized, possibly expanded or rebased draw.
//! Neither consults cached index ends nor reads past an index slice.

use crate::model::Error;
use crate::services::renderer::request::{DrawRequest, VertexStream};
use ash::vk::{self, Format as F};

const MAX_INDICES: u32 = 65_536;

pub(super) fn ends(draw: &DrawRequest) -> Option<(i64, i64)> {
    let offset = i64::from(draw.vertex_offset);
    let Some((bytes, kind)) = &draw.indices else {
        return Some((offset, offset + i64::from(draw.count.checked_sub(1)?)));
    };
    if draw.count > MAX_INDICES {
        return None;
    }
    let mut span = None;
    let mut include = |index: i64| {
        let record = index + offset;
        let (lo, hi) = span.unwrap_or((record, record));
        span = Some((lo.min(record), hi.max(record)));
    };
    let n = draw.count as usize;
    match *kind {
        vk::IndexType::UINT16 => {
            for word in bytes.as_chunks::<2>().0.iter().take(n) {
                include(i64::from(u16::from_le_bytes(*word)));
            }
        }
        vk::IndexType::UINT32 => {
            for word in bytes.as_chunks::<4>().0.iter().take(n) {
                include(i64::from(u32::from_le_bytes(*word)));
            }
        }
        _ => return None,
    }
    span
}

/// Byte widths of the current PS4 vertex formats (`renderer/vertex_formats.rs`).
fn width(format: F) -> Option<i128> {
    Some(match format {
        F::R8_UNORM | F::R8_SNORM => 1,
        F::R16_SFLOAT | F::R16_UNORM | F::R16_SNORM | F::R8G8_UNORM | F::R8G8_SNORM => 2,
        F::R32_SFLOAT
        | F::R16G16_SFLOAT
        | F::R16G16_UNORM
        | F::R16G16_SNORM
        | F::R8G8B8A8_UNORM
        | F::R8G8B8A8_SNORM
        | F::R8G8B8A8_USCALED
        | F::A2B10G10R10_UNORM_PACK32
        | F::A2B10G10R10_SNORM_PACK32
        | F::A2R10G10B10_UNORM_PACK32
        | F::A2R10G10B10_SNORM_PACK32 => 4,
        F::R32G32_SFLOAT
        | F::R16G16B16A16_SFLOAT
        | F::R16G16B16A16_UNORM
        | F::R16G16B16A16_SNORM => 8,
        F::R32G32B32_SFLOAT => 12,
        F::R32G32B32A32_SFLOAT => 16,
        _ => return None,
    })
}

pub(super) fn check(
    stream: &VertexStream,
    vertices: Option<(i64, i64)>,
    instances: u32,
    robust: bool,
) -> Result<&'static str, Error> {
    let (Some((lo, hi)), Some(last), Some(width)) =
        (vertices, instances.checked_sub(1), width(stream.format))
    else {
        return Ok("unchecked");
    };
    let (lo, hi) = if stream.per_instance {
        (0, i64::from(last))
    } else {
        (lo, hi)
    };
    let start = |i| i128::from(i) * i128::from(stream.stride) + i128::from(stream.offset);
    let (from, to) = (start(lo), start(hi) + width);
    let bytes = stream.bytes.len().max(1);
    if from >= 0 && to <= bytes as i128 {
        return Ok("inside");
    }
    if robust {
        return Ok("robust-outside");
    }
    Err(Error::Request(format!(
        "vertex stream {} {:?} offset {} stride {} needs [{from},{to}) of {bytes} bytes \
         without robust access",
        stream.location, stream.format, stream.offset, stream.stride
    )))
}
