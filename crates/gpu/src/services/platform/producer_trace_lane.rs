//! Read only the final placement metadata, under the existing recording guard.

use super::{LaneDispatch, Place, WaveStream, vk};
use crate::services::platform::in_flight::PROGRAM;
use crate::services::platform::producer_trace::{Binding, Lane, Placement};
use ash::vk::Handle;

pub(super) fn observe(
    stream: &mut WaveStream,
    command: vk::CommandBuffer,
    scratch: vk::Buffer,
    run: &LaneDispatch<'_>,
    places: &[Place],
) {
    let Some(trace) = stream.producers.as_mut() else {
        return;
    };
    let lane = Lane {
        run: stream.opened,
        retired: stream.retired,
        ordinal: stream.queued,
        command: command.as_raw(),
        scratch: scratch.as_raw(),
        program: PROGRAM.get(),
        key: run.key,
        groups: run.groups,
    };
    let bindings = run.ranges.iter().zip(places).map(binding);
    trace.record(lane, run.ranges.len(), bindings);
}

fn binding((range, place): (&super::super::LaneRange, &Place)) -> Binding {
    let (offset, size, place) = match place {
        Place::Direct {
            buffer,
            offset,
            size,
            before,
        } => {
            let location = Placement::Direct {
                buffer: buffer.as_raw(),
                prefix: *before,
            };
            (*offset, *size, location)
        }
        Place::Copied {
            spans,
            slot,
            size,
            filled,
        } => {
            let copy = Placement::Copy {
                spans: spans.len(),
                filled: *filled,
            };
            (*slot, *size, copy)
        }
        Place::Kept { slot, size, filled } => (*slot, *size, Placement::Kept { filled: *filled }),
    };
    Binding {
        index: range.binding,
        guest: range.address,
        logical: range.bytes,
        padded: range.padded,
        stored: range.stored,
        offset,
        size,
        place,
    }
}

#[cfg(test)]
#[path = "tests/producer_trace_lane.rs"]
mod tests;
