//! Reconstruct the order in sets::stage_set. Every sampled descriptor pushes one view,
//! but only an ordinary texture pushes an image. Attachment views follow both stages.
use std::sync::Arc;

use super::super::super::{
    DrawObjects, key_parts, sampler_cache::Sampler, sampler_key::SamplerKey,
};
use crate::services::platform::render::sets::shown_view;
use crate::services::platform::resources::{Image, ImageView, ViewKey};
use crate::services::renderer::request::{Bound, GuestRange, TextureBytes, TextureKey};
use ash::vk::DescriptorType;

pub(super) struct Owners<'a, I, V, S> {
    pub pipeline: usize,
    pub images: &'a [Arc<I>],
    pub views: &'a [Arc<V>],
    pub samplers: &'a [Arc<S>],
    pub attachments: usize,
    pub greatest: Option<f32>,
    pub hazard: bool,
}

// Comparison only, never dereferenced, serialized or compared across owner lifetimes.
fn token<T>(owner: &Arc<T>) -> usize {
    Arc::as_ptr(owner) as usize
}

impl<'a> Owners<'a, Image, ImageView, Sampler> {
    pub(super) fn borrow(draw: &'a DrawObjects) -> Self {
        Self {
            pipeline: token(&draw.pipeline),
            images: &draw.textures,
            views: &draw.views,
            samplers: &draw.samplers,
            attachments: draw.attachments.iter().flatten().count(),
            greatest: draw.context.max_anisotropy,
            hazard: !draw.feedback.is_empty()
                || !draw.parts.is_empty()
                || !draw.shared_parts.is_empty()
                || !draw.storage_targets.is_empty()
                || !draw.stored.is_empty()
                || !draw.table_targets.is_empty()
                || !draw.sampled_targets.is_empty(),
        }
    }
}

#[derive(Default)]
pub(super) struct Snapshot {
    pipeline: usize,
    layout: [(u32, DescriptorType); 16],
    images: [Option<(TextureKey, ViewKey, usize, usize)>; 5],
    samplers: [Option<(SamplerKey, usize)>; 3],
    guests: [Option<GuestRange>; 16],
}

fn variant(bound: &Bound) -> u64 {
    use crate::services::renderer::request::StreamBytes;
    match bound {
        Bound::Storage(StreamBytes::Read(_)) => 1,
        Bound::Storage(StreamBytes::Kept(_)) => 2,
        Bound::Guest(range) if range.stored.is_some() => 3,
        Bound::Guest(_) => 4,
        Bound::Gds(_) => 5,
        Bound::Words(_) => 6,
        Bound::Texture(_) => 7,
        Bound::Target(..) => 8,
        Bound::Stored(..) => 9,
        Bound::Sampler(_) => 10,
        Bound::StorageImage(_) => 11,
        Bound::Table(_) => 12,
    }
}

impl Snapshot {
    pub(super) fn read<I, V, S>(
        vertex: &[(u32, Bound)],
        pixel: &[(u32, Bound)],
        owners: Owners<'_, I, V, S>,
        row: &mut [u64; 10],
    ) -> Option<Self> {
        let mut current = Self {
            pipeline: owners.pipeline,
            ..Self::default()
        };
        let (mut images, mut views, mut samplers, mut words) = (0, 0, 0, 0);
        if owners.hazard {
            row[0] |= 2;
        }
        for (i, (binding, bound)) in vertex.iter().chain(pixel).enumerate() {
            let bit = 1 << i;
            row[1] |= variant(bound) << (4 * i);
            let start = if i < vertex.len() { 0 } else { vertex.len() };
            if current.layout[start..i].iter().any(|v| v.0 == *binding) {
                row[0] |= 4;
            }
            let kind = key_parts::kind(bound);
            current.layout[i] = (*binding, kind);
            if i < vertex.len() && kind != DescriptorType::STORAGE_BUFFER {
                row[0] |= 4;
            }
            match bound {
                Bound::Guest(range) => {
                    current.guests[i] = Some(*range);
                    if range.stored.is_some() {
                        row[0] |= 2;
                    }
                }
                Bound::Storage(_) => {}
                Bound::Gds(_) => row[0] |= 2,
                Bound::Words(_) => words += 1,
                Bound::Texture(spec) => {
                    row[2] |= bit;
                    if let (Some(slot), Some(image), Some(view)) = (
                        current.images.get_mut(views),
                        owners.images.get(images),
                        owners.views.get(views),
                    ) {
                        let key = shown_view(&spec.view, spec.key.format);
                        *slot = Some((spec.key, key, token(image), token(view)));
                        if let TextureBytes::Kept(kept) = &spec.bytes {
                            if token(&kept.image) == token(image) {
                                row[3] |= bit;
                            } else {
                                row[0] |= 8;
                            }
                        }
                    }
                    images += 1;
                    views += 1;
                }
                Bound::Target(..) | Bound::Stored(..) => {
                    row[0] |= 2;
                    views += 1;
                }
                Bound::Sampler(spec) => {
                    row[4] |= bit;
                    if let (Some(slot), Some(owner)) = (
                        current.samplers.get_mut(samplers),
                        owners.samplers.get(samplers),
                    ) {
                        *slot = Some((SamplerKey::new(spec, owners.greatest), token(owner)));
                    }
                    samplers += 1;
                }
                Bound::Table(_) | Bound::StorageImage(_) => row[0] |= 4,
            }
        }
        if (views, samplers, words) != (5, 3, 1) {
            row[0] |= 4;
        }
        if images != owners.images.len()
            || views + owners.attachments != owners.views.len()
            || samplers != owners.samplers.len()
        {
            row[0] |= 8;
        }
        (row[0] & (4 | 8) == 0).then_some(current)
    }

    pub(super) fn compare(&self, old: &Self, row: &mut [u64; 10]) {
        if self.pipeline != old.pipeline || self.layout != old.layout {
            row[0] |= 16;
            return;
        }
        row[0] |= 32;
        let mut images = self.images.iter().zip(&old.images);
        let mut samplers = self.samplers.iter().zip(&old.samplers);
        for (i, (_, kind)) in self.layout.iter().enumerate() {
            let bit = 1 << i;
            let (key, owner, view) = match *kind {
                DescriptorType::SAMPLED_IMAGE => {
                    let Some((Some(a), Some(b))) = images.next() else {
                        continue;
                    };
                    ((a.0, a.1) == (b.0, b.1), a.2 == b.2, a.3 == b.3)
                }
                DescriptorType::SAMPLER => {
                    let Some((Some(a), Some(b))) = samplers.next() else {
                        continue;
                    };
                    (a.0 == b.0, a.1 == b.1, false)
                }
                _ => {
                    if let (Some(a), Some(b)) = (self.guests[i], old.guests[i])
                        && a != b
                    {
                        row[9] |= bit;
                    }
                    continue;
                }
            };
            row[5] |= u64::from(key) << i;
            row[6] |= u64::from(owner) << i;
            row[7] |= u64::from(view) << i;
        }
        row[8] = row[5] & row[6] & (row[7] | row[4]);
    }
}
