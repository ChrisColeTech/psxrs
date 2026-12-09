//! A wave-model dispatch's images (`shader::WaveImage`, docs/waves/M7.md §14). Each slot's
//! T# and S# are read where the module's paths name them, as a draw's are (`stages.rs`
//! `words_at`). The texture is bound as the drawn target's image when one is at its address
//! (`bound::target_read`, as a draw samples one), else its texels are read from guest memory
//! for this dispatch, as a PS5 dispatch's sampled image is (`gfx10/dispatch_images.rs`). The
//! S# becomes the device's sampler as a draw's does (`samplers.rs`). The words bound go to
//! the module, which checks its registers hold them. An image the dispatch stores to is a
//! storage binding of the same surface: a drawn target keeps what was stored on the device,
//! where draws sample it; any other is written back to its guest memory after the dispatch,
//! so the memory holds what the console's would.

use ash::vk;
use os::GuestAccess;
use os::sections::GuestSections;
use shader::wave_layout::{PARAM_SAMPLER_WORD, PARAM_SLOT_WORDS, PARAM_USER_WORDS};
use shader::{TexelNumber, WaveModule};

use super::bound::target_read;
use super::gfx10::dispatch_images::{texels, texture_span};
use super::request::SamplerSpec;
use super::samplers;
use super::stages::words_at;
use super::textures::integer_formats::texel_number;
use super::textures::stored_key;
use super::wave_time::{Phase, Timeline};
use crate::model::Error;
use crate::model::descriptors::{Sampler, Texture};
use crate::services::platform::{DispatchImage, RenderDevice, WaveDispatch, WaveRunner};

/// What a dispatch of a wave module binds: its images, its samplers by binding, and the
/// params words (the user data, then each slot's T# and S#).
struct Bound {
    images: Vec<DispatchImage>,
    samplers: Vec<(u32, SamplerSpec)>,
    params: Vec<u32>,
    /// The images it stores to that aren't drawn targets: their memory is written after.
    written: Vec<Texture>,
}

fn refuse<T>(text: String) -> Result<T, Error> {
    Err(Error::Unsupported(text))
}

fn bound(
    module: &WaveModule,
    user: &[u32],
    guest: &dyn GuestAccess,
    is_target: &dyn Fn(u64) -> bool,
) -> Result<Bound, Error> {
    let mut params = user.to_vec();
    params.resize(PARAM_USER_WORDS as usize, 0);
    let (mut images, mut samplers, mut written) = (Vec::new(), Vec::new(), Vec::new());
    for image in &module.images {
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
        let (key, view) = stored_key(&described, image.shape, (false, integers))?;
        let target = target_read(&described, is_target(at));
        let texels = match target {
            true => None,
            false => {
                let (texture, bytes, _) = texture_span(described)?;
                Some(texels(&texture, bytes, guest)?)
            }
        };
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
        if std::env::var_os("PSXRS_DIAG_WAVE_IMAGES").is_some() {
            let (levels, stored, shape) = (described.levels, image.stored, image.shape);
            eprintln!(
                "diag image {at:#x} levels {levels} base {} stored {stored} target {target} \
                 shape {shape:?}",
                described.base_level
            );
        }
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
    })
}

/// Puts a stored image's texels in its guest memory, which then holds what the dispatch
/// stored (as `gfx10/stored_back.rs` reads one back); the device lets the image go.
fn write_back(device: &mut RenderDevice, texture: &Texture, guest: &dyn GuestAccess) -> Ran {
    let at = texture.address;
    let surface = texture.surface()?;
    let layout = surface.layout()?;
    let taken = device.take_stored(at, u64::from(surface.element_bytes))?;
    let levels = taken.ok_or_else(|| Error::Driver(format!("no stored image at {at:#x}")))?;
    let mut raw = vec![0; usize::try_from(layout.bytes).unwrap_or(usize::MAX)];
    guest.read(at, &mut raw)?;
    for (level, texels) in layout.levels.iter().zip(&levels) {
        surface.write_level(&mut raw, level, 0, texels)?;
    }
    guest.write(at, &raw)?;
    Ok(())
}

type Ran = Result<(), Error>;

/// One dispatch of a compiled wave module.
pub(crate) struct WaveRun<'a> {
    pub module: &'a WaveModule,
    /// Names the module's pipeline across dispatches.
    pub key: u64,
    pub user: &'a [u32],
    pub groups: [u32; 3],
    pub gds: Option<vk::Buffer>,
}

fn dispatch<'a>(run: &'a WaveRun<'_>, params: &'a [u32]) -> WaveDispatch<'a> {
    WaveDispatch {
        key: run.key,
        spirv: &run.module.spirv,
        invocations: run.module.invocations(),
        shared_bytes: run.module.shared_bytes,
        params,
        groups: run.groups,
        gds: run.gds,
    }
}

/// Runs the dispatch over guest memory; a module that reads images runs with them held by
/// the render `device`, which only such a module needs.
pub(crate) fn run_wave(
    runner: &mut WaveRunner,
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
        let found = bound(run.module, run.user, guest, &|_| false)?;
        watch.mark(Phase::Bound);
        let ran = runner.run(&dispatch(&found.params), sections, (&mut [], &[]));
        watch.finish(Phase::Waited);
        return ran;
    };
    let found = bound(run.module, run.user, guest, &|at| device.holds_target(at))?;
    watch.mark(Phase::Bound);
    let params = found.params;
    let ran = device.dispatch_with(&found.images, &found.samplers, |images, samplers| {
        runner.run(&dispatch(&params), sections, (images, samplers))
    });
    watch.mark(Phase::Waited);
    ran?;
    for texture in &found.written {
        write_back(device, texture, guest)?;
    }
    watch.finish(Phase::Written);
    Ok(())
}
