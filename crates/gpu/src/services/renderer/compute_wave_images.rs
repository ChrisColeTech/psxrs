//! A wave-model dispatch's images (`shader::WaveImage`, docs/waves/M7.md §14). Each slot's
//! T# and S# are read where the module's paths name them, as a draw's are (`stages.rs`
//! `words_at`). The texture is bound as the drawn target it reads (the one at its address, or
//! a depth target's stencil aspect, `stencil_planes.rs`), else its texels are read from guest
//! memory, as a PS5 dispatch's are (`gfx10/dispatch_images.rs`). The S# becomes the device's
//! sampler as a draw's does (`samplers.rs`). The module checks its registers hold the words.
//! An image the dispatch stores to is a storage binding of the same surface: a drawn target
//! keeps what was stored on the device, where draws sample it; any other is written back to
//! its guest memory after the dispatch, so the memory holds what the console's would.

use os::{GuestAccess, sections::GuestSections};
use shader::wave_layout::{
    PARAM_SAMPLER_WORD, PARAM_SLOT_WORDS, PARAM_STORE_ORDER_WORD, PARAM_USER_WORDS,
};
use shader::{TexelNumber, WaveModule};

use super::compute_store_orders::wave_order_word;
use super::request::SamplerSpec;
use super::samplers;
use super::stages::words_at;
use super::textures::integer_formats::texel_number;
use super::textures::stored_key;
use super::wave_texels::TexelCache;
use super::wave_time::{Phase, Timeline};
use crate::model::Error;
use crate::model::descriptors::{Sampler, Texture};
use crate::services::platform::{DispatchImage, RenderDevice, WaveRunner};

#[path = "compute_wave_kept.rs"]
mod kept;
#[path = "compute_wave_written.rs"]
mod written;

use written::write_back;
pub(crate) use written::write_levels;

/// What a dispatch of a wave module binds: its images, its samplers by binding, and the
/// params words (the user data, then each slot's T# and S#).
pub(super) struct Bound {
    pub images: Vec<DispatchImage>,
    pub samplers: Vec<(u32, SamplerSpec)>,
    pub params: Vec<u32>,
    /// The images it stores to that aren't drawn targets: their memory is written after.
    pub written: Vec<Texture>,
    /// Each stored slot's index and T#, whose order word the device's target says; filled in
    /// later when bound with no device (`compute_wave_later.rs`).
    pub stored: Vec<(usize, Texture)>,
}

fn refuse<T>(text: String) -> Result<T, Error> {
    Err(Error::Unsupported(text))
}

pub(super) fn bound(
    module: &WaveModule,
    user: &[u32],
    guest: &dyn GuestAccess,
    is_target: &dyn Fn(u64) -> Option<u64>,
    (keeps, cache): (Option<&RenderDevice>, &mut TexelCache),
) -> Result<Bound, Error> {
    let mut params = user.to_vec();
    params.resize(PARAM_USER_WORDS as usize, 0);
    let (mut images, mut samplers, mut written) = (Vec::new(), Vec::new(), Vec::new());
    let mut stored = Vec::new();
    let mut read: kept::Read = Vec::new();
    for (index, image) in module.images.iter().enumerate() {
        if image.short {
            return refuse(format!(
                "a wave-model image read through a four-word T# at {}",
                image.texture
            ));
        }
        let words = words_at(&image.texture, user, guest, 8)?;
        let mut slot = [0u32; PARAM_SLOT_WORDS as usize];
        slot[..8].copy_from_slice(&words);
        let described = Texture::from_words(slot[..8].try_into().unwrap_or_default());
        let at = described.address;
        if texel_number(described.number_format) != image.number {
            let number = described.number_format;
            return refuse(format!(
                "a wave-model image at {at:#x} of number type {number}, compiled for {:?} texels",
                image.number
            ));
        }
        let integers = image.number != TexelNumber::Float;
        let (mut key, view) = stored_key(&described, image.shape, (false, integers))?;
        let sampled = kept::sampled_target(&described, image.stored, is_target)?;
        let target = sampled.is_some();
        key.address = sampled.unwrap_or(at);
        if image.stored {
            // A stored slot has no S#: its first word is the view's channel order.
            if keeps.is_some() {
                slot[PARAM_STORE_ORDER_WORD as usize] = wave_order_word(&described, keeps)?;
            }
            stored.push((index, described));
        }
        super::wave_tsharps::image(image.binding, &described, sampled, guest);
        let reads = (&mut read, &mut *cache);
        let texels = kept::texels_for(&described, target, keeps, &key, reads, guest)?;
        if image.stored && !target {
            // One surface may be written through two T#s, one showing more levels: the
            // write-back needs the layout that covers every level the device image holds.
            match written.iter().position(|it: &Texture| it.address == at) {
                Some(found) if written[found].levels < described.levels => {
                    written[found] = described;
                }
                Some(_) => {}
                None => written.push(described),
            }
        }
        images.push(DispatchImage {
            binding: image.binding,
            element: 0,
            key,
            view,
            stored: image.stored,
            read: false,
            atomic: false,
            target: target.then_some(described),
            texels,
        });
        if let Some(path) = &image.sampler {
            let words = words_at(path, user, guest, 4)?;
            let first = PARAM_SAMPLER_WORD as usize;
            slot[first..first + 4].copy_from_slice(&words);
            let described =
                Sampler::from_words(slot[first..first + 4].try_into().unwrap_or_default());
            let spec = samplers::sampler(&described)?;
            let spec = match integers {
                true => samplers::point(spec),
                false => spec,
            };
            samplers.push((image.sampler_binding(), spec));
        }
        params.extend(slot);
    }
    Ok(Bound {
        images,
        samplers,
        params,
        written,
        stored,
    })
}

#[path = "compute_wave_run.rs"]
mod run;
pub(crate) use run::WaveRun;
pub(crate) use run::dispatch;

/// Runs the dispatch over guest memory; a module that reads images runs with them held by
/// the render `device`, which only such a module needs.
pub(crate) fn run_wave(
    (runner, cache): (&mut WaveRunner, &mut TexelCache),
    run: &WaveRun<'_>,
    (guest, sections): (&dyn GuestAccess, &dyn GuestSections),
    device: Option<&mut RenderDevice>,
) -> Result<(), Error> {
    let mut watch = Timeline::new(run.key, run.groups, run.module.images.len());
    let dispatch = |params| dispatch(run, params);
    let Some(device) = device.filter(|_| !run.module.images.is_empty()) else {
        if !run.module.images.is_empty() {
            let text = "a wave-model program that reads images, with no render device to hold them";
            return refuse(text.into());
        }
        let found = bound(run.module, run.user, guest, &|_| None, (None, cache))?;
        watch.mark(Phase::Bound);
        // Its params are the user data alone: it goes into the stream (`wave_stream.rs`).
        let ran = runner.run(&dispatch(&found.params), sections, (&mut [], &[]), true);
        watch.finish(Phase::Waited);
        return ran;
    };
    // The T#s it binds are read through `guest`, which waits for a dispatch in flight that
    // may write them (`platform/wave_flight.rs`).
    let found = bound(
        run.module,
        run.user,
        guest,
        &|at| device.sampled_target(at),
        (Some(&*device), cache),
    )?;
    watch.mark(Phase::Bound);
    super::wave_tsharps::drawn_stencil(device, &found.images);
    let params = found.params;
    let ran = device.dispatch_with(&found.images, &found.samplers, |images, samplers| {
        runner.run(&dispatch(&params), sections, (images, samplers), false)
    });
    watch.mark(Phase::Waited);
    ran?;
    for texture in &found.written {
        write_back(device, texture, guest)?;
    }
    watch.finish(Phase::Written);
    Ok(())
}
