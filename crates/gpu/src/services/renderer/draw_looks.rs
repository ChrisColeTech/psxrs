//! A PS4 draw's first pass (cut 1, `docs/waves/X9-PRESENT.md`). From the draw's descriptors,
//! read once for both passes (`draw_words.rs`), it works out every range the draw will look
//! at: its indices, each vertex stream's reach and each texture's bytes, each since the stamp
//! its kept bytes have now. Then it looks at all of them in one `watch_many` (`look_batch.rs`).
//! **Nothing is read from those ranges here**, so each range's look comes before its read.
//!
//! A stream's reach follows the draw's least and greatest index, which are known only once its
//! indices are read. Here they are the ones kept with the kept index bytes, which are the
//! draw's whenever the watch says those bytes are unchanged; when they aren't, a stream's range
//! may differ, and then its use looks by itself. Nothing here refuses the draw: what it can't
//! work out is left to the second pass, which refuses it by name as before.

use os::GuestAccess;
use shader::{BufferResource, ImageResource, ImageShape};

use super::bindings::{self, fixed, index_range, unindexed};
use super::bound::{Device, target_read};
use super::bound_buffer;
use super::first_pass::{FirstPass, Kept};
use super::look_batch::Look;
use super::stages::Stage;
use super::texture_reads::texture_watch;
use super::vertex_range::{Fetch, Reach};
use crate::model::Draw;
use crate::model::descriptors::{BufferView, Texture};
use crate::services::measured::{Span, spent};

/// Works out the draw's looks and makes them, in one call. `pool` is the read pool on one
/// thread, or the looking stage's own (`first_pass.rs`).
pub(super) fn look_once(
    draw: &Draw,
    (vertex, pixel): (&Stage, &Stage),
    memory: &dyn GuestAccess,
    (device, robust): (Device<'_>, bool),
    pool: &mut impl FirstPass,
) {
    let mut looks = Vec::new();
    let ends = match index_range(draw) {
        Some((at, kind)) => {
            looks.push((at.0, at.1, pool.since(Kept::Streams, at)));
            pool.index_ends(at, kind)
        }
        None => Some(unindexed(draw)),
    };
    let offset = bindings::vertex_offset(vertex).ok();
    let reach = ends
        .zip(offset)
        .map(|(ends, offset)| Reach::indexed(ends, offset, draw.instances));
    streams(vertex, memory, (reach, robust), pool, &mut looks);
    for stage in [vertex, pixel] {
        textures(stage, memory, device, pool, &mut looks);
    }
    pool.batch(memory, looks);
}

/// Each vertex stream's range as `bindings::streams` will read it, when the draw's `reach`
/// is known.
fn streams(
    vertex: &Stage,
    memory: &dyn GuestAccess,
    (reach, robust): (Option<Reach>, bool),
    pool: &mut impl FirstPass,
    looks: &mut Vec<Look>,
) {
    let plan = &vertex.module.stream_reads;
    let words = pool.words().prepare(plan, &vertex.user_data, memory);
    let Some(reach) = reach else {
        return;
    };
    let mut values = words.values();
    let mut ranges = Vec::new();
    for input in &vertex.module.resources.vertex_inputs {
        let fetch = vertex.fetch.as_ref();
        let attribute =
            fetch.and_then(|fetch| fetch.attributes.get(usize::from(input.fetch_index)));
        let (Some(attribute), Some(Some(words))) = (attribute, values.next()) else {
            break;
        };
        let view = BufferView::from_words(fixed(words));
        let per_instance = attribute.index_register != 0;
        let fetch = Fetch::new(&view, u32::from(attribute.offset), per_instance);
        let Ok(range) = reach.checked(fetch, robust) else {
            break;
        };
        ranges.push((view.address + range.start, range.length));
    }
    drop(values);
    // A range once: a later stream of the same range shares the first one's bytes, or looks
    // since the stamp the first one's read kept, which no look here can have.
    for at in ranges {
        let look = (at.0, at.1, pool.since(Kept::Streams, at));
        if !looks.contains(&look) {
            looks.push(look);
        }
    }
}

/// Each copied buffer's and each texture's range as `bound::bound` will read it, with each
/// texture's set-up kept for that pass.
fn textures(
    stage: &Stage,
    memory: &dyn GuestAccess,
    (is_target, kept, host, _): Device<'_>,
    pool: &mut impl FirstPass,
    looks: &mut Vec<Look>,
) {
    let plan = &stage.module.resources;
    let words = pool
        .words()
        .prepare(&stage.module.reads, &stage.user_data, memory);
    // A buffer under the card's copy limit is copied (`bound.rs`); one it stores to is not.
    let copied = |(words, buffer): (Option<&[u32]>, &BufferResource)| {
        let view = BufferView::from_words(fixed(words?));
        let count = view.bytes();
        let watched = !buffer.stored && host.copies(count) && bound_buffer::watched(count);
        Some(watched.then_some((view.address, count)))
    };
    let buffers: Vec<(u64, u64)> = words
        .values()
        .zip(&plan.buffers)
        .map_while(copied)
        .flatten()
        .collect();
    // The words are laid out buffers first, then images (`Plan::bindings`).
    let described = |(words, image): (Option<&[u32]>, &ImageResource)| {
        Some((Texture::from_words(fixed(words?)), image.shape))
    };
    let images: Vec<(Texture, ImageShape)> = words
        .values()
        .skip(plan.buffers.len())
        .zip(&plan.images)
        .map_while(described)
        .collect();
    for at in buffers {
        let look = (at.0, at.1, pool.since(Kept::Buffers, at));
        if !looks.contains(&look) {
            looks.push(look);
        }
    }
    for (texture, shape) in images {
        if target_read(&texture, is_target(texture.address).is_some()) {
            continue;
        }
        let Ok(set_up) = pool.words().set_up(&texture, shape) else {
            break;
        };
        let (key, _, count) = set_up;
        // Each use of a texture takes its own answer, so one used twice is looked at twice.
        let kept = spent(Span::KeptLookups, || kept(&key));
        let since = texture_watch::since(kept.as_ref(), count);
        // Or an answer of this frame that still holds, with no look (`look_frame.rs`).
        let look = (key.address, count, since);
        if !pool.kept_look(memory, look) {
            looks.push(look);
        }
        pool.words().found((texture, shape), (set_up, kept));
    }
}

#[cfg(test)]
#[path = "tests/draw_looks.rs"]
mod tests;
