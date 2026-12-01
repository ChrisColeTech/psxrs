//! A developer's record (`PSXRS_X6_DRAW_LOG`): for each draw with depths from -1 to 1 (`range`),
//! the z of **every** vertex it uses, as a count and the least and greatest value. `draw_log`
//! shows only the start of each buffer. Nothing is worked out when the switch is off.
//!
//! This z is the third value of what the program fetches, before its own arithmetic, which
//! isn't run here. The matrix is in the draw's own line, at the start of its first buffer. A
//! draw whose z isn't known says so, so no such draw is without a line.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use ash::vk;
use shader::{FetchedBuffer, IndexSource, Input};

use super::build::Made;
use crate::constants::DRAW_LOG_ENV;
use crate::services::renderer::request::{Bound, DrawRequest};

/// V# formats of three and four 32-bit floats.
const FLOATS: [u32; 2] = [74, 77];
/// A V# channel select that takes the third value as it is.
const THIRD: u32 = 6;

/// Prints the line of a draw that has one, when the switch was on at the first such draw.
pub(super) fn log(made: &Made) {
    static WANTED: OnceLock<bool> = OnceLock::new();
    if made.request.viewport.min_depth < 0.0
        && *WANTED.get_or_init(|| std::env::var_os(DRAW_LOG_ENV).is_some())
    {
        eprintln!("draw log: {}", line(&made.request, &made.fetched));
    }
}

/// The values that `VertexIndex` takes in a draw. `offset` is added to each index.
fn vertices(indices: Option<&(Vec<u8>, vk::IndexType)>, count: u32, offset: i32) -> BTreeSet<u32> {
    let offset = offset.cast_unsigned();
    match indices {
        None => (0..count).map(|index| index.wrapping_add(offset)).collect(),
        Some((bytes, kind)) => {
            let size = if *kind == vk::IndexType::UINT32 { 4 } else { 2 };
            let index = |bytes: &[u8]| {
                let place = bytes.iter().rev();
                place.fold(0u32, |value, byte| value << 8 | u32::from(*byte))
            };
            let indices = bytes.chunks_exact(size).map(index);
            indices.map(|index| index.wrapping_add(offset)).collect()
        }
    }
}

/// The z of these vertices in a load's `bytes`, which start at its V#'s address.
fn depths(load: &FetchedBuffer, bytes: &[u8], vertices: &BTreeSet<u32>) -> String {
    let Some(IndexSource {
        input: Input::VertexId,
        base,
    }) = load.index
    else {
        return "z isn't known: its index isn't a vertex and a base".to_owned();
    };
    let select = load.descriptor[3] >> 6 & 7;
    if select != THIRD {
        return format!("z isn't known: it has channel select {select}");
    }
    let (mut least, mut most) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut nans, mut missing) = (0, 0);
    let first = u64::from(load.scalar_offset) + u64::from(load.offset) + 8;
    for vertex in vertices {
        let record = u64::from(vertex.wrapping_add(base)) * u64::from(load.stride());
        let place = usize::try_from(record + first).ok();
        let value = place.and_then(|at| bytes.get(at..)?.first_chunk::<4>());
        match value.map(|value| f32::from_le_bytes(*value)) {
            None => missing += 1,
            Some(z) if z.is_nan() => nans += 1,
            Some(z) => (least, most) = (least.min(z), most.max(z)),
        }
    }
    let count = vertices.len();
    format!("{count} vertices, z from {least:?} to {most:?}, {nans} NaN, {missing} not bound")
}

/// What is known about the draw's z, for each load of three or four floats.
pub(super) fn line(request: &DrawRequest, fetched: &[(u32, FetchedBuffer)]) -> String {
    let used = vertices(
        request.indices.as_ref(),
        request.count,
        request.vertex_offset,
    );
    let positions = fetched
        .iter()
        .filter(|(_, load)| FLOATS.contains(&(load.descriptor[3] >> 12 & 0x7f)));
    let mut found = Vec::new();
    for (binding, load) in positions {
        let mut bound = request.vertex.bound.iter();
        let bytes = bound.find_map(|(at, bound)| match bound {
            Bound::Storage(bytes) if at == binding => Some(bytes.as_slice()),
            _ => None,
        });
        let text = depths(load, bytes.unwrap_or_default(), &used);
        found.push(format!("binding {binding}: {text}"));
    }
    if found.is_empty() {
        found.push("z isn't known: no load has three or four floats".to_owned());
    }
    format!("vertex z of the draw above: {}", found.join("; "))
}

#[cfg(test)]
#[path = "tests/depth_log.rs"]
mod tests;
