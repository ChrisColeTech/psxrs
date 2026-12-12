//! Which render targets a draw's record holds (`draw_record.rs`): those the draw draws into
//! and those its stages sample, each once.

use ash::vk;

use super::super::request::{Bound, DepthSpec, DrawRequest, StageRequest, TargetSpec};
use crate::formats::draw_record::TargetImage;

/// A target's address, its stencil plane's address when a texture reads the plane (else 0),
/// and for one the draw draws into its spec and whether it is the depth target.
pub(super) type Used = (u64, u64, Option<(TargetSpec, bool)>);

/// The request's targets (`listed`).
pub(super) fn used(request: &DrawRequest) -> Vec<Used> {
    let colors: Vec<TargetSpec> = request.colors.iter().map(|it| it.target).collect();
    let stages = [Some(&request.vertex), request.pixel.as_ref()];
    let bound = stages.into_iter().flatten().flat_map(|stage| &stage.bound);
    let sampled: Vec<(u64, u64)> = bound
        .filter_map(|(_, bound)| match bound {
            Bound::Target(address, texture) => Some((*address, texture.address)),
            _ => None,
        })
        .collect();
    listed(&colors, request.depth.as_ref(), &sampled)
}

/// The colour targets, the depth target, then each target sampled (the target's address and
/// the address of the texture that reads it), each target once.
fn listed(colors: &[TargetSpec], depth: Option<&DepthSpec>, sampled: &[(u64, u64)]) -> Vec<Used> {
    let mut all: Vec<Used> = (colors.iter())
        .map(|color| (color.address, 0, Some((*color, false))))
        .collect();
    if let Some(depth) = depth {
        let plane = depth.stencil_plane.unwrap_or(0);
        all.push((depth.target.address, plane, Some((depth.target, true))));
    }
    for (address, texture) in sampled {
        // A texture at another address than its target reads the target's stencil plane.
        let plane = match texture == address {
            true => 0,
            false => *texture,
        };
        match all.iter_mut().find(|it| it.0 == *address) {
            Some(held) if held.1 == 0 => held.1 = plane,
            Some(_) => {}
            None => all.push((*address, plane, None)),
        }
    }
    all
}

/// How many bindings of each kind a stage has, for the record's line.
pub(super) fn kinds(stage: &StageRequest) -> String {
    const NAMES: [&str; 10] = [
        "copied buffer",
        "guest buffer",
        "words",
        "texture",
        "target",
        "stored",
        "storage image",
        "gds",
        "sampler",
        "table",
    ];
    let mut counts = [0u32; 10];
    for (_, bound) in &stage.bound {
        let kind = match bound {
            Bound::Storage(_) => 0,
            Bound::Guest(_) => 1,
            Bound::Words(_) => 2,
            Bound::Texture(_) => 3,
            Bound::Target(..) | Bound::Attachment(_) => 4,
            Bound::Stored(..) => 5,
            Bound::StorageImage(_) => 6,
            Bound::Gds(_) => 7,
            Bound::Sampler(_) => 8,
            Bound::Table(_) => 9,
        };
        counts[kind] += 1;
    }
    let named = NAMES.iter().zip(counts).filter(|(_, count)| *count > 0);
    let parts: Vec<String> = named
        .map(|(name, count)| format!("{count} {name}"))
        .collect();
    parts.join(", ")
}

/// One target of a record, for its line: what it is and how the draw uses it.
pub(super) fn line(target: &TargetImage, request: &DrawRequest) -> String {
    let blend = (request.colors.iter())
        .find(|color| color.target.address == target.address)
        .map(|color| format!(", colour {} blend {:?}", color.index, color.blend));
    let use_ = match (target.drawn, target.depth) {
        (true, true) => "drawn into (depth)",
        (true, false) => "drawn into",
        (false, _) => "sampled",
    };
    format!(
        "target {:#x} {}x{} {:?} levels {} layers {}, {use_}{}, plane {:#x}, {} texel bytes, \
         {} stencil bytes",
        target.address,
        target.width,
        target.height,
        vk::Format::from_raw(target.format),
        target.levels,
        target.layers,
        blend.unwrap_or_default(),
        target.plane,
        target.texels.len(),
        target.stencil.len()
    )
}

#[cfg(test)]
#[path = "tests/draw_record_targets.rs"]
mod tests;
