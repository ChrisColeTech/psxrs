//! A gfx7 dispatch in the wave model (docs/waves/M7.md §12): a wave of 64 lanes run as two
//! subgroups of 32, reading and writing guest memory by address. The module is compiled once
//! per program and state; a program the wave compiler refuses goes on to the checked path
//! (`compute_state.rs`), whose error then names the wave model's refusal too.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use os::GuestAccess;
use shader::{ImageShape, ShaderBinary, TexelNumber, WaveModule};

use super::compute_state::{DispatchState, Key, Numbers, refused};
use super::compute_wave_images::{WaveRun, run_wave};
use super::recorder::Recorder;
use super::stages::words_at;
use super::textures::integer_formats::texel_number;
use crate::constants::tiling::{IMAGE_1D_ARRAY, IMAGE_2D_ARRAY};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::executor::QueuedWrite;
use crate::services::platform::{Compute, WaveRunner};

#[path = "compute_wave_store.rs"]
mod store;

/// What each of the module's images of integer texels holds, and each image's shape where
/// its T#'s type says another than the module's, by binding, from the T#s: none when the
/// module already has them right. A cube's T# is a 2D array of six faces whatever the
/// instruction declares (`da`), as shadPS4's `GetViewType` reads it; a 2D array's T# with `da`
/// clear is one layer of it, a 2D view.
pub(crate) fn texel_numbers(
    module: &WaveModule,
    user: &[u32],
    guest: &dyn GuestAccess,
) -> Result<Numbers, Error> {
    let (mut numbers, mut shapes) = (Vec::new(), Vec::new());
    for image in module.images.iter().filter(|image| !image.short) {
        let words = words_at(&image.texture, user, guest, 8)?;
        let described = Texture::from_words(words[..8].try_into().unwrap_or_default());
        let number = texel_number(described.number_format);
        if number != TexelNumber::Float {
            numbers.push((image.binding, number));
        }
        let shape = ImageShape::of_type(described.kind).map(|shape| match shape {
            ImageShape::Layers if described.kind == IMAGE_2D_ARRAY => match image.shape {
                ImageShape::Plane => ImageShape::Plane,
                _ => shape,
            },
            ImageShape::LineLayers if described.kind == IMAGE_1D_ARRAY => match image.shape {
                ImageShape::Line => ImageShape::Line,
                _ => shape,
            },
            shape => shape,
        });
        if let Some(shape) = shape.filter(|shape| *shape != image.shape) {
            shapes.push((image.binding, shape));
        }
    }
    Ok((numbers, shapes))
}

impl DispatchState {
    /// Runs the wave-model dispatches put off (`platform/wave_batch.rs`) to their end.
    pub(super) fn settle(&mut self) -> Result<(), Error> {
        match &mut self.runner {
            Some(runner) => runner.settle().map(drop),
            None => Ok(()),
        }
    }

    /// A packet's write after the dispatches put off, made in order by the device: false when
    /// none is put off (`platform/wave_batch.rs`).
    pub(super) fn after(&mut self, write: QueuedWrite) -> Result<bool, Error> {
        let Some(runner) = &mut self.runner else {
            return Ok(false);
        };
        match write {
            QueuedWrite::Word { address, value } => runner.label(address, value),
            QueuedWrite::Copy {
                source,
                target,
                bytes,
            } => runner.copy(source, target, bytes),
        }
    }

    /// What the writes queued after the dispatches leave at `address` (`WaveRunner`).
    pub(super) fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        self.runner.as_ref()?.queued_word(address)
    }

    /// Runs the dispatch in the wave model: `None` once it has run, the refusal when the wave
    /// compiler refuses the program.
    pub(super) fn wave(
        &mut self,
        key: &Key,
        binary: &ShaderBinary,
        groups: [u32; 3],
        (memory, recorder): (&dyn GuestAccess, &Recorder),
        hash: u64,
    ) -> Result<Option<String>, Error> {
        let DispatchState {
            context,
            compute,
            waves,
            numbered,
            runner,
            texels,
            wrote,
            store,
            wave_bank,
            ..
        } = self;
        let compile = |binary: &ShaderBinary| {
            store::compile(store.as_deref(), binary, key.2)
                .map_err(|error| format!("the wave model refuses it: {error}"))
        };
        let compiled = waves.entry(key.clone()).or_insert_with(|| compile(binary));
        let mut module = match compiled {
            Ok(module) => &*module,
            Err(refusal) => return Ok(Some(refusal.clone())),
        };
        // Images of integer texels, or of another shape than their instructions say: compiled
        // again for what each T# says, as a draw's are.
        let user = &binary.registers.user_sgprs;
        if let Some(runner) = runner.as_mut().filter(|_| !module.images.is_empty()) {
            // Its T#s are read from guest memory a dispatch put off may write.
            runner.settle()?;
        }
        let numbers = texel_numbers(module, user, memory)?;
        if !numbers.0.is_empty() || !numbers.1.is_empty() {
            let wanted = (key.clone(), numbers);
            let compiled = numbered.entry(wanted.clone()).or_insert_with(|| {
                let mut binary = binary.clone();
                (
                    binary.registers.texel_numbers,
                    binary.registers.image_shapes,
                ) = wanted.1;
                compile(&binary)
            });
            module = match compiled {
                Ok(module) => module,
                Err(refusal) => return Ok(Some(refusal.clone())),
            };
        }
        let sections = memory.sections().ok_or_else(|| {
            let text = "the wave model reads guest memory by address, which isn't kept as \
                        sections here";
            refused(hash, text.to_owned())
        })?;
        let runner = match runner {
            Some(runner) => runner,
            empty => empty.insert(WaveRunner::create(Arc::clone(context), wave_bank.clone())?),
        };
        let gds = match module.uses_gds {
            true => {
                let compute = match compute {
                    Some(compute) => compute,
                    empty => empty.insert(Compute::create(Arc::clone(context))?),
                };
                Some(compute.gds_buffer()?)
            }
            false => None,
        };
        super::shader_dump::dump(hash, "compute", &module.spirv);
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        // A second compile's pipeline is its own: its texels' numbers and its images' shapes.
        module
            .images
            .iter()
            .for_each(|image| (image.number, image.shape).hash(&mut hasher));
        super::wave_time::named(hasher.finish(), hash);
        let run = WaveRun {
            module,
            key: hasher.finish(),
            user: &binary.registers.user_sgprs,
            groups,
            gds,
        };
        let ran = match module.images.is_empty() {
            true => run_wave((runner, texels), &run, (memory, sections), None),
            false => {
                let mut device = recorder.device()?;
                run_wave(
                    (runner, texels),
                    &run,
                    (memory, sections),
                    Some(&mut device),
                )
            }
        };
        ran.map_err(|error| refused(hash, format!("the wave model's run: {error}")))?;
        let stores = module.images.iter().any(|image| image.stored);
        *wrote = module.writes_memory || stores;
        Ok(None)
    }
}
