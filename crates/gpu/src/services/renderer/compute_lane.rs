//! **Diagnostic, never for play.** With `PSXRS_DIAG_LANE_PATH` set (to anything but `0`), a
//! gfx7 dispatch tries the lane path first (docs/16 §6.1, docs/waves/W1c.md): a program it
//! refuses, or a dispatch it can't bind, goes on to the wave model and then the checked path as
//! before. Each program's first refusal is printed once, with its hash. Unset, nothing changes.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use os::GuestAccess;
use shader::{DispatchModule, ShaderBinary, compile_lane};

use super::compute_lane_for::COMPILES;
use super::compute_lane_run::{Lane, LaneFor, LaneRun, run_lane, uses_gds};
use super::compute_state::{DispatchState, Key};
use super::recorder::Recorder;
use crate::model::Error;
use crate::services::platform::{Compute, LaneMemory};

/// The environment variable that turns the lane path on.
const SWITCH: &str = "PSXRS_DIAG_LANE_PATH";

/// Whether the lane path is on (read once).
pub(super) fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var(SWITCH).is_ok_and(|it| it != "0"))
}

type Numbered = (Key, LaneFor);

/// The lane modules, by program, state and texel numbers, and the memory they bind from.
#[derive(Default)]
pub(super) struct LaneState {
    modules: HashMap<Numbered, Result<DispatchModule, String>>,
    memory: Option<LaneMemory>,
    told: HashSet<u64>,
}

impl LaneState {
    fn tell(&mut self, hash: u64, text: &str) {
        if self.told.insert(hash) {
            eprintln!("lane path: program {hash:016x} goes to the wave model: {text}");
        }
    }
}

impl DispatchState {
    /// Runs the dispatch on the lane path: true once it has run, false when the lane path
    /// refuses it (the caller goes on to the wave model).
    pub(super) fn lane(
        &mut self,
        key: &Key,
        binary: &ShaderBinary,
        groups: [u32; 3],
        (memory, recorder): (&dyn GuestAccess, &Recorder),
        hash: u64,
    ) -> Result<bool, Error> {
        // It reads guest memory a wave-model dispatch put off may write.
        self.settle()?;
        let Some(sections) = memory.sections() else {
            self.lane
                .tell(hash, "guest memory isn't kept as sections here");
            return Ok(false);
        };
        let DispatchState {
            context,
            compute,
            texels,
            lane,
            ..
        } = self;
        let compute = match compute {
            Some(compute) => compute,
            empty => empty.insert(Compute::create(Arc::clone(context))?),
        };
        let lane_memory = match &mut lane.memory {
            Some(memory) => memory,
            empty => empty.insert(LaneMemory::create(Arc::clone(context))?),
        };
        let mut wanted = LaneFor::default();
        // Planning, then compiled for the T#s' words and the untyped loads' formats, then for
        // the texel numbers (`compute_lane_for.rs`).
        for _ in 0..COMPILES {
            let compiled = lane.modules.entry((key.clone(), wanted.clone()));
            let compiled = compiled.or_insert_with(|| {
                compile_lane(&wanted.binary(binary)).map_err(|error| error.to_string())
            });
            let module = match compiled {
                Ok(module) => &*module,
                // A planning compile its 2D images refuse: compiled for no T# assumed instead.
                Err(_) if wanted.tables.is_none() => {
                    wanted = wanted.unassumed();
                    continue;
                }
                Err(refusal) => {
                    let text = refusal.clone();
                    lane.tell(hash, &text);
                    return Ok(false);
                }
            };
            let gds = match uses_gds(module) {
                true => Some(compute.gds_buffer()?),
                false => None,
            };
            let run = LaneRun {
                module,
                user: &binary.registers.user_sgprs,
                groups,
                gds,
                compiled: &wanted,
            };
            let images = !module.resources().images.is_empty();
            let mut device = match images || !module.resources().built_images.is_empty() {
                true => Some(recorder.device()?),
                false => None,
            };
            let parts = (&mut *lane_memory, &mut *compute, &mut *texels);
            match run_lane(parts, &run, (memory, sections), device.as_deref_mut())? {
                Lane::Ran { .. } => return Ok(true),
                Lane::Again(found) => wanted = found,
                Lane::Refused(text) => {
                    lane.tell(hash, &text);
                    return Ok(false);
                }
            }
        }
        lane.tell(hash, "its descriptors changed after the last compile");
        Ok(false)
    }
}
