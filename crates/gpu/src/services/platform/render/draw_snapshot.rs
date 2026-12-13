//! PS4 request and the objects actually retained for it. Only `PSXRS_DIAG_FLIGHT=1`.

use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::RenderDevice;
use crate::model::Error;
use crate::services::platform::in_flight::probe;
use crate::services::renderer::request::{Bound, DrawRequest, StreamBytes};
use ash::vk::{self, Handle};

#[path = "draw_fetch.rs"]
mod fetch;

const INPUTS: usize = 8;
const EDGE: usize = 32;

pub(super) fn waited(buffer: vk::CommandBuffer, success: bool) {
    if probe::enabled() {
        probe::waited(buffer, success);
    }
}

/// A bounded fingerprint of the request, not a checksum of all bytes or a guest reread.
fn sample(bytes: &StreamBytes) -> String {
    let mut hash = DefaultHasher::new();
    let len = bytes.len();
    len.hash(&mut hash);
    bytes[..len.min(EDGE)].hash(&mut hash);
    bytes[len.saturating_sub(EDGE)..].hash(&mut hash);
    let source = match bytes {
        StreamBytes::Read(_) => "read",
        StreamBytes::Kept(_) => "kept",
    };
    format!("{source} {len} edge {:016x}", hash.finish())
}

pub(super) fn prepare(draw: &DrawRequest, robust: bool) -> Result<Option<String>, Error> {
    if !probe::enabled() {
        return Ok(None);
    }
    describe(draw, robust).map(Some)
}

fn describe(draw: &DrawRequest, robust: bool) -> Result<String, Error> {
    let (count, instances, offset) = (draw.count, draw.instances, draw.vertex_offset);
    let mut out = format!("{count}x{instances} offset {offset} robust {robust}");
    if let Some((bytes, kind)) = &draw.indices {
        let _ = write!(out, " index {kind:?} {}", sample(bytes));
    }
    let ends = fetch::ends(draw);
    let _ = write!(
        out,
        " lowered reach {ends:?} streams {}",
        draw.streams.len()
    );
    for stream in draw.streams.iter().take(INPUTS) {
        let range = fetch::check(stream, ends, instances, robust)?;
        let _ = write!(
            out,
            "\n      stream {} {:?} stride {} +{} instance {} {range} {}",
            stream.location,
            stream.format,
            stream.stride,
            stream.offset,
            stream.per_instance,
            sample(&stream.bytes)
        );
    }
    for (set, stage) in std::iter::once(&draw.vertex).chain(&draw.pixel).enumerate() {
        let _ = write!(out, "\n      set {set} bindings {}", stage.bound.len());
        for (binding, bound) in stage.bound.iter().take(INPUTS) {
            match bound {
                Bound::Storage(bytes) => {
                    let _ = write!(out, " b{binding} storage {}", sample(bytes));
                }
                Bound::Guest(range) => {
                    let _ = write!(out, " b{binding} {range:?}");
                }
                Bound::Words(bytes) => {
                    let _ = write!(out, " b{binding} words {}", bytes.len());
                }
                _ => {}
            }
        }
    }
    Ok(out)
}

pub(super) fn record(device: &RenderDevice, snapshot: Option<String>) {
    let Some(snapshot) = snapshot else { return };
    let Some(objects) = device.batch.draws.last() else {
        return;
    };
    let n = device.batch.draws.len();
    let pipeline = objects.pipeline.pipeline.as_raw();
    let epoch = device.held.descriptors.epoch;
    let mut out = format!("draw #{n} pipeline {pipeline:#x} arena epoch {epoch} sets");
    for set in objects.sets.iter().take(INPUTS) {
        let _ = write!(out, " {:#x}", set.as_raw());
    }
    let _ = write!(out, " imports");
    for chunk in objects.guest_chunks.iter().take(INPUTS) {
        let _ = write!(out, " {:#x}", chunk.buffer.as_raw());
    }
    let _ = write!(out, " {snapshot}\n      places");
    let vertices = objects.vertex_buffers.iter().take(INPUTS).enumerate();
    for (slot, place) in vertices {
        let _ = write!(
            out,
            " v{slot} {:?}+{}:{}",
            place.buffer, place.offset, place.size
        );
    }
    if let Some(place) = &objects.index_buffer {
        let _ = write!(out, " i {:?}+{}:{}", place.buffer, place.offset, place.size);
    }
    probe::draw(device.commands.buffer, n, out);
}

#[cfg(test)]
#[path = "tests/draw_snapshot.rs"]
mod tests;
