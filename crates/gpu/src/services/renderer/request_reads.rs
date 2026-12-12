//! A draw's reads (`docs/waves/FLWIN-BIND.md`): from its shell (`request_draw.rs`) and guest
//! memory, its indices, vertex streams and both stages' bindings, which complete its request.
//! It reads no register: what it needs of them is in the shell, taken at the draw's packet.

use std::sync::Mutex;

use os::GuestAccess;

use super::bindings;
use super::bindings::index_range;
use super::bound;
use super::draw_looks;
use super::draw_trace;
use super::first_pass::{IndexEnds, Looked};
use super::pool::Pool;
use super::quad_list;
use super::recorder::Recorder;
use super::refuse;
use super::request::{Bound, DrawRequest};
use super::request_draw::Shell;
use super::vertex_range::Reach;
use crate::model::Error;
use crate::services::measured::Span;
use crate::services::measured::draw_path::{Part, scope, spent};
use crate::services::phases::{Phase, timed};

#[cfg(test)]
#[path = "tests/delayed_inputs.rs"]
mod delayed_inputs;

/// The draw's request, its reads made into buffers of `pool`. `recorder` says which textures
/// are targets and kept images. `looked` is its first pass when the looking stage made it
/// (`docs/waves/BIND-FL.md`), with where to leave the ends of the index bytes kept for it.
pub(super) fn reads(
    shell: Shell,
    (pool, looked): (&mut Pool, Option<(Looked, &Mutex<IndexEnds>)>),
    recorder: &Recorder,
    memory: &dyn GuestAccess,
) -> Result<DrawRequest, Error> {
    let Shell {
        mut request,
        vertex,
        pixel,
        draw,
        primitive,
        drawn,
        gds,
        traced,
        ..
    } = shell;
    let is_target = |address: u64| recorder.sampled_target(address, &drawn);
    let kept = |key: &super::request::TextureKey| recorder.kept_texture(key);
    let device: bound::Device = (&is_target, &kept, &*recorder.host_spans, gds);
    timed(Phase::Reads, || {
        let _prepare = scope(Part::Prepare);
        pool.draw_begins();
        let robust = recorder.robust_buffers();
        // One look for every range the draw will read, before any is read (cut 1), made here
        // or by the looking stage before this draw's reads began.
        let stages = (&vertex, &pixel);
        let ends = match looked {
            Some((looked, ends)) => {
                pool.looks.put(looked.answers);
                pool.draw_words.put_draw(looked.words);
                Some(ends)
            }
            None => {
                let device = (device, robust);
                spent(Span::FirstPasses, || {
                    draw_looks::look_once(&draw, stages, memory, device, pool)
                });
                None
            }
        };
        let indices = || quad_list::indices(&draw, memory, pool, primitive);
        let prepared = spent(Span::Indices, indices)?;
        if let Some(((at, kind), shared)) = index_range(&draw).zip(ends)
            && let Some(kept) = pool.kept_index_ends(at, kind)
        {
            IndexEnds::kept(shared, at, kind, kept);
        }
        // A developer's bisect (`PSXRS_DIAG_INDEX`): one window of a program's indices.
        let hashes = (vertex.hash, pixel.hash);
        if let Some([enable, address, control]) = traced {
            let (extent, viewport) = (request.extent, &request.viewport);
            eprintln!(
                "draw trace pixel {:016x} inputs ENA {enable:#x} ADDR {address:#x} \
                 DB_SHADER_CONTROL {control:#x} extent {}x{} viewport {viewport:?}",
                pixel.hash, extent.width, extent.height
            );
        }
        let (indices, ends, count) = super::index_window::narrowed(hashes, prepared);
        let offset = bindings::vertex_offset(&vertex)?;
        let reach = Reach::indexed(ends, offset, draw.instances);
        let streams = spent(Span::Streams, || {
            bindings::streams(&vertex, (memory, &mut *pool), &reach, robust)
        })?;
        request.streams = streams;
        request.indices = indices;
        request.count = count;
        request.vertex_offset = reach.lowered(offset)?;
        let vertex_bound = spent(Span::Bindings, || {
            bindings::bound(&vertex, memory, device, &mut *pool)
        });
        request.vertex.bound = vertex_bound?;
        let pixel_bound = spent(Span::Bindings, || {
            bindings::bound(&pixel, memory, device, &mut *pool)
        });
        if let Some(stage) = request.pixel.as_mut() {
            stage.bound = pixel_bound?;
        }
        let _tail = scope(Part::Tail);
        own_depth(&request)?;
        Ok(request)
    })
}

/// Diagnostic refusal at the request boundary, before the draw is recorded.
fn own_depth(request: &DrawRequest) -> Result<(), Error> {
    if !draw_trace::refuse_own_depth() {
        return Ok(());
    }
    let Some(depth) = &request.depth else {
        return Ok(());
    };
    if request.depth_test.write || depth.clear.is_some() {
        return Ok(());
    }
    let address = depth.target.address;
    let stages = std::iter::once(&request.vertex).chain(&request.pixel);
    let mut bound = stages.flat_map(|stage| &stage.bound);
    if bound.any(|(_, bound)| matches!(bound, Bound::Target(at, _) if *at == address)) {
        return refuse(format!(
            "a draw that samples its own read-only depth at {address:#x} \
             (PSXRS_DIAG_REFUSE_OWN_DEPTH)"
        ));
    }
    Ok(())
}
