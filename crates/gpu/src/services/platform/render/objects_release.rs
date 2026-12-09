//! Releasing a finished batch's draws (`objects.rs`), each kind of object in its own phase so
//! the progress line says which costs what.

use super::objects::DrawObjects;
use super::parts::PartImages;
use crate::services::phases::{Phase, timed};

/// Releases a finished batch's draws. What is left (leases, places, pipelines) is `releases`.
/// Views go before the images they show. The batch has finished: its parts' images are kept for
/// later batches.
pub(super) fn release(mut draws: Vec<DrawObjects>, images: &mut PartImages) {
    let mut each = |phase, take: &dyn Fn(&mut DrawObjects)| {
        timed(phase, || draws.iter_mut().for_each(take));
    };
    each(Phase::ReleaseViews, &|draw| draw.destroy_views());
    each(Phase::ReleaseSamplers, &|draw| draw.destroy_samplers());
    each(Phase::ReleaseTextures, &|draw| draw.textures.clear());
    each(Phase::ReleaseOthers, &|draw| {
        draw.kept_streams.clear();
        // Before the parts: their first holders give them back to the pool.
        draw.shared_parts.clear();
        drop((draw.rectangles.take(), draw.samples.take()));
    });
    let parts = draws.iter_mut().flat_map(|draw| draw.parts.drain(..));
    timed(Phase::ReleaseParts, || {
        parts.for_each(|part| images.give(part))
    });
    timed(Phase::Releases, || drop(draws));
}
