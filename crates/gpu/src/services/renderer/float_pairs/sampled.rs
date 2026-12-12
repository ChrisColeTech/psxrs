//! A draw's textures over targets of two floats, checked against the targets as they were
//! before the draw (`FloatPairs::targets` hands this out with each draw): on the binding thread,
//! where the draw's bindings are made (`docs/waves/FLWIN-BIND.md`).

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::{FORMAT, Used};
use crate::model::Error;
use crate::services::renderer::request::{Bound, DrawRequest, StageRequest};

/// The targets of two floats as one draw finds them, and what the device can do with them.
#[derive(Clone)]
pub(in crate::services::renderer) struct Sampled {
    pub(super) features: vk::FormatFeatureFlags,
    pub(super) used: Arc<HashMap<u64, Used>>,
}

impl Sampled {
    /// Refuses a draw that samples a target of two floats in a way it can't.
    pub fn check(&self, request: &DrawRequest) -> Result<(), Error> {
        let mut stages = std::iter::once(&request.vertex).chain(&request.pixel);
        stages.try_for_each(|stage| self.sampled(stage))
    }

    pub(super) fn sampled(&self, stage: &StageRequest) -> Result<(), Error> {
        for (_, bound) in &stage.bound {
            if let Bound::Target(address, texture) = bound
                && let Some(used) = self.used.get(address)
            {
                used.texture(texture)?;
                if filters(stage) {
                    need(
                        self.features,
                        vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR,
                    )?;
                }
            }
        }
        Ok(())
    }
}

pub(super) fn need(
    features: vk::FormatFeatureFlags,
    feature: vk::FormatFeatureFlags,
) -> Result<(), Error> {
    match features.contains(feature) {
        true => Ok(()),
        false => Err(Error::Unsupported(format!(
            "a target of two 32-bit floats: this device has no {feature:?} for {FORMAT:?}"
        ))),
    }
}

/// Whether one of the stage's samplers, any of which may read any of its textures, filters.
fn filters(stage: &StageRequest) -> bool {
    stage.bound.iter().any(|(_, bound)| match bound {
        Bound::Sampler(it) => {
            [it.magnify, it.minify].contains(&vk::Filter::LINEAR)
                || it.mip == vk::SamplerMipmapMode::LINEAR
                || it.anisotropy.is_some()
        }
        _ => false,
    })
}
