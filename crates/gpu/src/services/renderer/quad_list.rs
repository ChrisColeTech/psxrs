//! A quad list (primitive type 19) draws two triangles from each four vertices: (0, 1, 2) and
//! (0, 2, 3). The console draws it as a patch list; here the indices are expanded to a triangle
//! list, so the vertex fetch, reach and raster state are the triangle list's.
//! reference-matched: shadPS4 `video_core/amdgpu/regs_vertex.h:26` (`QuadList = 19`),
//! `backend/spirv/emit_spirv_quad_rect.cpp:136-175` (its passthrough quad TCS orders the four
//! vertices 1, 2, 0, 3, the two triangles of the quad).

use ash::vk;
use os::GuestAccess;

use super::bindings;
use super::pool::Pool;
use super::request::StreamBytes;
use crate::model::Draw;
use crate::model::Error;

/// The draw's index bytes and width, its least and greatest vertex, and the count to draw.
type Prepared = (
    Option<(StreamBytes, vk::IndexType)>,
    Option<(u32, u32)>,
    u32,
);

/// `QUAD_LIST`.
const QUAD_LIST: u32 = 19;

/// The draw's indices, expanded to triangles when it is a quad list; also the vertex count to
/// draw (the expanded index count for a quad list).
pub(super) fn indices(
    draw: &Draw,
    memory: &dyn GuestAccess,
    pool: &mut Pool,
    primitive: u32,
) -> Result<Prepared, Error> {
    let (mut indices, mut ends) = bindings::indices(draw, memory, pool)?;
    let mut count = draw.count;
    if primitive != QUAD_LIST {
        return Ok((indices, ends, count));
    }
    let values: Vec<u32> = match &indices {
        Some((bytes, vk::IndexType::UINT16)) => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u32::from(u16::from_le_bytes(*b)))
            .collect(),
        Some((bytes, _)) => bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect(),
        None => (0..count).collect(),
    };
    let mut expanded = Vec::with_capacity(values.len() / 4 * 6);
    for quad in values.as_chunks::<4>().0 {
        expanded.extend([quad[0], quad[1], quad[2]]);
        expanded.extend([quad[0], quad[2], quad[3]]);
    }
    let bytes: Vec<u8> = expanded.iter().flat_map(|it| it.to_le_bytes()).collect();
    ends = expanded
        .iter()
        .copied()
        .fold(None, |ends: Option<(u32, u32)>, index| {
            Some(match ends {
                None => (index, index),
                Some((low, high)) => (low.min(index), high.max(index)),
            })
        });
    count = expanded.len() as u32;
    indices = Some((StreamBytes::Read(bytes), vk::IndexType::UINT32));
    Ok((indices, ends, count))
}
