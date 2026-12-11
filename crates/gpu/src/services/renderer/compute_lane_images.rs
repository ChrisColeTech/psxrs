//! A lane-path dispatch's images (docs/waves/W1c.md §1), through the image path the draws and
//! the wave model use: each T# `DispatchModule::lane_inputs` resolved is bound as the drawn
//! target it reads (including a depth target's stencil plane), else as a surface the
//! device keeps, else with its texels read from guest memory (`wave_texels.rs`); each S# is
//! the device's sampler (`samplers.rs`), a point sampler for an image of integer texels, as
//! the wave model and shadPS4 read one. A stored image that isn't a drawn target is written
//! back to guest memory after the dispatch (`write_back`).

use std::sync::Arc;

use os::GuestAccess;
use shader::{DispatchInputs, DispatchModule, ImageShape, Place, TexelNumber, ValueId, ValueKind};

use super::bound::target_read;
use super::compute_wave_images::write_levels;
use super::gfx10::dispatch_images::texture_span;
use super::request::SamplerSpec;
use super::samplers;
use super::textures::integer_formats::texel_number;
use super::textures::stored_key;
use super::wave_texels::TexelCache;
use crate::model::Error;
use crate::model::descriptors::{Sampler, Texture};
use crate::services::platform::{DispatchImage, RenderDevice};

/// What a lane dispatch binds besides its buffers.
pub(crate) struct LaneImages {
    pub images: Vec<DispatchImage>,
    pub samplers: Vec<(u32, SamplerSpec)>,
    /// The stored images that aren't drawn targets: written back after the dispatch.
    pub written: Vec<Texture>,
}

/// The shape the module declares for an image binding, and whether it stores to it.
fn declared(module: &DispatchModule, binding: u32) -> Option<(ImageShape, bool)> {
    let plan = module.resources();
    let image = plan.images.iter().find(|it| it.binding == binding);
    let built = plan.built_images.iter().find(|it| it.binding == binding);
    image
        .map(|it| (it.shape, it.stored))
        .or_else(|| built.map(|it| (it.shape, false)))
}

/// The binding of the image or sampler value `id`.
fn binding_of(module: &DispatchModule, id: ValueId) -> Option<u32> {
    let plan = module.resources();
    let images = plan.images.iter().map(|it| (it.value, it.binding));
    let built = plan.built_images.iter().map(|it| (it.value, it.binding));
    let samplers = plan.samplers.iter().map(|it| (it.value, it.binding));
    let made = plan.built.iter().map(|it| (it.value, it.binding));
    let mut all = images.chain(built).chain(samplers).chain(made);
    all.find(|(value, _)| *value == id)
        .map(|(_, binding)| binding)
}

/// The sampler bindings that filter an image of integer texels.
fn integer_samplers(module: &DispatchModule, integers: &[u32]) -> Vec<u32> {
    let values = module.program().values.iter();
    let pairs = values.filter_map(|value| match &value.kind {
        ValueKind::Sample { image, sampler, .. } => Some((*image, *sampler)),
        _ => None,
    });
    let integer = |image| binding_of(module, image).is_some_and(|it| integers.contains(&it));
    let found = pairs.filter(|(image, _)| integer(*image));
    found
        .filter_map(|(_, sampler)| binding_of(module, sampler))
        .collect()
}

/// Each image binding whose T# holds integer texels, and what they are: the module must be
/// compiled for them (`ShaderRegisters::texel_numbers`). An atomic's image is `R32ui` already.
pub(crate) fn texel_numbers(
    module: &DispatchModule,
    inputs: &DispatchInputs<'_>,
) -> Vec<(u32, TexelNumber)> {
    let mut numbers = Vec::new();
    for (binding, words) in &inputs.images {
        let atomic = atomic(module, *binding);
        let number = texel_number(Texture::from_words(*words).number_format);
        if number != TexelNumber::Float && !atomic {
            numbers.push((*binding, number));
        }
    }
    numbers.sort_by_key(|it| it.0);
    numbers
}

fn atomic(module: &DispatchModule, binding: u32) -> bool {
    let mut uses = module.accesses().iter().filter(|it| it.binding == binding);
    uses.any(|it| matches!(it.place, Place::Atomic(_)))
}

/// The images and samplers `inputs` names, as the device binds them.
pub(crate) fn lane_images(
    module: &DispatchModule,
    inputs: &DispatchInputs<'_>,
    (guest, keeps, cache): (&dyn GuestAccess, Option<&RenderDevice>, &mut TexelCache),
) -> Result<LaneImages, Error> {
    if !inputs.table_images.is_empty() {
        let text = "a lane-path dispatch that binds a bindless table of images".to_owned();
        return Err(Error::Unsupported(text));
    }
    let sampled_target = |at| keeps.and_then(|device| device.sampled_target(at));
    let (mut images, mut written, mut integers) = (Vec::new(), Vec::<Texture>::new(), Vec::new());
    let mut read: Vec<(Texture, Arc<Vec<Vec<u8>>>)> = Vec::new();
    for &(binding, words) in &inputs.images {
        let missing = || Error::Driver(format!("the lane module has no image at {binding}"));
        let (shape, stored) = declared(module, binding).ok_or_else(missing)?;
        let described = Texture::from_words(words);
        let atomic = atomic(module, binding);
        let integer = texel_number(described.number_format) != TexelNumber::Float;
        if integer && !atomic {
            integers.push(binding);
        }
        let (mut key, view) = stored_key(&described, shape, (atomic, integer && !atomic))?;
        let sampled = sampled_target(described.address).filter(|_| target_read(&described, true));
        if stored && sampled.is_some_and(|at| at != described.address) {
            let at = described.address;
            return Err(Error::Unsupported(format!(
                "a lane-path store to the stencil plane at {at:#x}"
            )));
        }
        let target = sampled.is_some();
        key.address = sampled.unwrap_or(described.address);
        let kept = !target && keeps.is_some_and(|device| device.keeps(&key));
        let texels = match target || kept {
            true => None,
            false => Some(match read.iter().find(|(it, _)| *it == described) {
                Some((_, levels)) => Arc::clone(levels),
                None => {
                    let (texture, bytes, _) = texture_span(described)?;
                    let levels = cache.levels(&texture, bytes, guest)?;
                    read.push((described, Arc::clone(&levels)));
                    levels
                }
            }),
        };
        if stored && !target {
            match written
                .iter()
                .position(|it| it.address == described.address)
            {
                Some(found) if written[found].levels < described.levels => {
                    written[found] = described;
                }
                Some(_) => {}
                None => written.push(described),
            }
        }
        let loads = module.accesses().iter();
        let reads = stored
            && loads
                .filter(|it| it.binding == binding)
                .any(|it| !it.stores);
        images.push(DispatchImage {
            binding,
            element: 0,
            key,
            view,
            stored,
            read: reads && !atomic,
            atomic,
            target: target.then_some(described),
            texels,
        });
    }
    let points = integer_samplers(module, &integers);
    let mut found = Vec::new();
    for &(binding, words) in &inputs.samplers {
        let spec = samplers::sampler(&Sampler::from_words(words))?;
        let spec = match points.contains(&binding) {
            true => samplers::point(spec),
            false => spec,
        };
        found.push((binding, spec));
    }
    Ok(LaneImages {
        images,
        samplers: found,
        written,
    })
}

/// A stored image's texels back to its guest memory, as the wave model writes one back.
pub(crate) fn write_back(
    device: &mut RenderDevice,
    texture: &Texture,
    guest: &dyn GuestAccess,
) -> Result<(), Error> {
    let at = texture.address;
    let surface = texture.surface()?;
    let taken = device.take_stored(at, u64::from(surface.element_bytes))?;
    let levels = taken.ok_or_else(|| Error::Driver(format!("no stored image at {at:#x}")))?;
    write_levels(guest, texture, &levels)
}
