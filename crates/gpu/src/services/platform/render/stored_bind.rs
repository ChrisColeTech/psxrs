//! Binding a dispatch's surfaces (`stored.rs`): each target's parts or kept image gets its
//! views and any texels to upload, and the samplers are held, then the dispatch runs with them.
//! What it may still use after a run that did not wait is returned (`DispatchKeep`).

use std::sync::Arc;

use super::super::RenderDevice;
use super::super::sampler_cache::Sampler;
use super::stored_parts::{Surface, upload, view};
use super::stored_surfaces::Owned;
use super::{Bound, DispatchKeep, Held, Ran, target_parts};
use crate::model::Error;
use crate::services::platform::compute_images::BoundImage;
use crate::services::platform::resources::{Image, ImageView};
use crate::services::renderer::request::SamplerSpec;

impl RenderDevice {
    pub(super) fn run_surfaces<T>(
        &mut self,
        (samplers, run): (
            &[(u32, SamplerSpec)],
            impl FnOnce(Bound<'_, '_>, Held<'_>) -> Ran<T>,
        ),
        surfaces: &[Surface<'_>],
        owned: &mut [Owned],
    ) -> (Ran<T>, DispatchKeep) {
        if let Err(error) =
            target_parts::prepare(&self.context, &mut self.held.unwaited, surfaces, owned)
        {
            return (Err(error), DispatchKeep::default());
        }
        let mut views: Vec<Arc<ImageView>> = Vec::new();
        let mut bound = Vec::with_capacity(surfaces.len());
        let mut keep = DispatchKeep::default();
        let prepared = self.bind_surfaces(surfaces, owned, samplers, &mut views, &mut bound);
        keep.views = views;
        let value = match prepared {
            Ok(held) => {
                let bound_samplers: Vec<_> = held.iter().map(|(at, it)| (*at, it.handle)).collect();
                let value = run(&mut bound[..], &bound_samplers[..]);
                keep.uploads = bound
                    .iter_mut()
                    .filter_map(|image| image.upload.take().map(|(buffer, _)| buffer))
                    .collect();
                keep.samplers = held.into_iter().map(|(_, sampler)| sampler).collect();
                value
            }
            Err(error) => Err(error),
        };
        (value, keep)
    }

    fn bind_surfaces<'a>(
        &mut self,
        surfaces: &[Surface<'_>],
        owned: &'a mut [Owned],
        samplers: &[(u32, SamplerSpec)],
        views: &mut Vec<Arc<ImageView>>,
        bound: &mut Vec<BoundImage<'a>>,
    ) -> Result<Vec<(u32, Arc<Sampler>)>, Error> {
        for ((key, bindings), surface) in surfaces.iter().zip(owned.iter_mut()) {
            if let Owned::Target(target, _, parts) = surface {
                bound.extend(target_parts::bind(
                    self, key, target, parts, bindings, views,
                )?);
                continue;
            }
            let mut shown = Vec::with_capacity(bindings.len());
            for wanted in bindings {
                let made = view(self, surface.image(), key, wanted)?;
                shown.push((wanted.binding, wanted.element, made.handle, wanted.stored));
                views.push(made);
            }
            // A surface's longest level view has every level the merged image holds; a
            // shorter one's texels stop at its last level.
            let texels = bindings
                .iter()
                .filter_map(|it| it.texels.as_deref())
                .max_by_key(|it| it.len());
            // A kept sampled image that holds these texels takes no upload.
            let texels = texels.filter(|_| !surface.holds_texels());
            bound.push(BoundImage {
                stored: bindings.iter().any(|it| it.stored),
                upload: texels
                    .map(|it| upload(&self.context, key, it))
                    .transpose()?,
                image: surface.image_mut(),
                views: shown,
            });
        }
        // The cache may let a sampler go; these hold it until the dispatch is done.
        samplers
            .iter()
            .map(|(binding, spec)| Ok((*binding, self.held.samplers.get(spec)?)))
            .collect()
    }
}

/// Takes the parts' images out of the surfaces, to be held past the dispatch.
pub(super) fn parts(owned: &mut [Owned]) -> Vec<Image> {
    let targets = owned.iter_mut().filter_map(|surface| match surface {
        Owned::Target(_, _, parts) => Some(std::mem::take(parts)),
        _ => None,
    });
    targets.flatten().map(|part| part.image).collect()
}
