//! A gfx7 dispatch in the wave model (docs/waves/M7.md §12): a wave of 64 lanes run as two
//! subgroups of 32, reading and writing guest memory by address. The module is compiled once
//! per program and state; a program the wave compiler refuses goes on to the checked path
//! (`compute_state.rs`), whose error then names the wave model's refusal too.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use os::GuestAccess;
use shader::{ShaderBinary, compile_wave};

use super::compute_state::{DispatchState, Key, refused};
use super::compute_wave_images::{WaveRun, run_wave};
use super::recorder::Recorder;
use crate::model::Error;
use crate::services::platform::{Compute, WaveRunner};

impl DispatchState {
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
            runner,
            ..
        } = self;
        let compiled = waves.entry(key.clone()).or_insert_with(|| {
            compile_wave(binary, key.2)
                .map_err(|error| format!("the wave model refuses it: {error}"))
        });
        let module = match compiled {
            Ok(module) => module,
            Err(refusal) => return Ok(Some(refusal.clone())),
        };
        let sections = memory.sections().ok_or_else(|| {
            let text = "the wave model reads guest memory by address, which isn't kept as \
                        sections here";
            refused(hash, text.to_owned())
        })?;
        let runner = match runner {
            Some(runner) => runner,
            empty => empty.insert(WaveRunner::create(Arc::clone(context))?),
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
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        let run = WaveRun {
            module,
            key: hasher.finish(),
            user: &binary.registers.user_sgprs,
            groups,
            gds,
        };
        let ran = match module.images.is_empty() {
            true => run_wave(runner, &run, (memory, sections), None),
            false => {
                let mut device = recorder.device()?;
                run_wave(runner, &run, (memory, sections), Some(&mut device))
            }
        };
        ran.map_err(|error| refused(hash, format!("the wave model's run: {error}")))?;
        Ok(None)
    }
}
