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
use super::compute_wave_later::held;
use super::stages::words_at;
use super::textures::integer_formats::texel_number;
use crate::constants::tiling::{IMAGE_1D_ARRAY, IMAGE_2D_ARRAY};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::Compute;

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
    /// Runs the dispatch in the wave model: `None` once it has run, the refusal when the wave
    /// compiler refuses the program.
    pub(super) fn wave(
        &mut self,
        key: &Key,
        binary: &ShaderBinary,
        groups: [u32; 3],
        (memory, recorder, before): super::live_reads::With<'_>,
        hash: u64,
    ) -> Result<Option<String>, Error> {
        // The wave model, and the checked path after it, may write guest memory anywhere:
        // the draws that read it as they run go to the queue first.
        before(None)?;
        let module = match self.wave_module(key, binary, memory)? {
            Ok(module) => module,
            Err(refusal) => return Ok(Some(refusal)),
        };
        let sections = memory.sections().ok_or_else(|| {
            let text = "the wave model reads guest memory by address, which isn't kept as \
                        sections here";
            refused(hash, text.to_owned())
        })?;
        let runner = self.runner_made()?;
        let mut runner = held(&runner)?;
        let texels = Arc::clone(&self.texels);
        let mut texels = held(&texels)?;
        let writes = self.plans.writes(key, binary, memory)?;
        let gds = match module.uses_gds {
            true => {
                let compute = match &mut self.compute {
                    Some(compute) => compute,
                    empty => empty.insert(Compute::create(Arc::clone(&self.context))?),
                };
                Some(compute.gds_buffer()?)
            }
            false => None,
        };
        let run = WaveRun {
            module: &module,
            key: pipeline_key(key, &module, hash),
            user: &binary.registers.user_sgprs,
            groups,
            gds,
            writes: writes.as_deref(),
        };
        let parts = (&mut *runner, &mut *texels);
        let ran = match module.images.is_empty() {
            true => run_wave(parts, &run, (memory, sections), None),
            false => {
                let mut device = recorder.device()?;
                run_wave(parts, &run, (memory, sections), Some(&mut device))
            }
        };
        ran.map_err(|error| refused(hash, format!("the wave model's run: {error}")))?;
        let stores = module.images.iter().any(|image| image.stored);
        self.wrote = module.writes_memory || stores;
        Ok(None)
    }

    /// The program's wave module, compiled once per key, and again for what its T#s say where
    /// its images hold integers or have another shape than their instructions: the wave
    /// compiler's refusal when it refuses.
    pub(super) fn wave_module(
        &mut self,
        key: &Key,
        binary: &ShaderBinary,
        memory: &dyn GuestAccess,
    ) -> Result<Result<Arc<WaveModule>, String>, Error> {
        let (store, waves) = (&self.store, &mut self.waves);
        let compile = |binary: &ShaderBinary| {
            let compiled = store::compile(store.as_deref(), binary, key.2);
            let compiled = compiled.map_err(|error| format!("the wave model refuses it: {error}"));
            compiled.map(Arc::new)
        };
        let module = match waves.entry(*key).or_insert_with(|| compile(binary)) {
            Ok(module) => Arc::clone(module),
            Err(refusal) => return Ok(Err(refusal.clone())),
        };
        // Its T#s are read from guest memory a dispatch in flight may write: the host's read
        // waits for it there (`platform/wave_flight.rs`).
        let numbers = texel_numbers(&module, &binary.registers.user_sgprs, memory)?;
        if numbers.0.is_empty() && numbers.1.is_empty() {
            return Ok(Ok(module));
        }
        let wanted = (*key, numbers);
        let compiled = self.numbered.entry(wanted.clone()).or_insert_with(|| {
            let mut binary = binary.clone();
            let registers = &mut binary.registers;
            (registers.texel_numbers, registers.image_shapes) = wanted.1;
            compile(&binary)
        });
        Ok(compiled.clone())
    }
}

/// The name of a wave module's pipeline across dispatches: its key, and a second compile's
/// texels' numbers and images' shapes. Told to the wave timeline with the program's `hash`.
pub(super) fn pipeline_key(key: &Key, module: &WaveModule, hash: u64) -> u64 {
    super::shader_dump::dump(hash, "compute", &module.spirv);
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    module
        .images
        .iter()
        .for_each(|image| (image.number, image.shape).hash(&mut hasher));
    let named = hasher.finish();
    super::wave_time::named(named, hash);
    named
}
