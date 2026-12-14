//! A gfx7 dispatch runs on the lane path (docs/16 §6.1, docs/waves/W1c.md, L1-GFX7.md): a
//! program it refuses, or a dispatch it can't bind, goes on to the wave model and then the
//! checked path. Each program's first refusal is printed once, with its hash and the reason.
//! **Diagnostic, never for play:** `PSXRS_DIAG_WAVE_MODEL` set (to anything but `0`) sends
//! every dispatch to the wave model, for an A/B.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

use shader::{DispatchModule, ShaderBinary, compile_lane};

use super::compute_lane_run::{COMPILES, Lane, LaneFor, LaneRun, run_with_reach, uses_gds};
use super::compute_state::{DispatchState, Key};
use crate::model::Error;
use crate::services::measured::dispatch_cost::{self, Part, Path};
use crate::services::platform::{Compute, WaveRunner};

pub(super) mod reach;
#[cfg(test)]
mod tests;

/// Whether the lane path is on: unless the wave model is forced (read once).
pub(super) fn wanted() -> bool {
    const SWITCH: &str = "PSXRS_DIAG_WAVE_MODEL";
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var(SWITCH).is_ok_and(|it| it != "0"))
}

type Numbered = (Key, LaneFor);

struct Compiled {
    module: DispatchModule,
    key: u64,
    reach: Option<Box<[(u32, u32)]>>,
}

/// The lane modules, by program, state and texel numbers, each with its pipeline's key.
#[derive(Default)]
pub(super) struct LaneState {
    modules: HashMap<Numbered, Result<Compiled, String>>,
    /// What each program last ran compiled for: its next dispatch starts there, not planning.
    last: HashMap<Key, LaneFor>,
    told: HashSet<u64>,
}

impl LaneState {
    fn tell(&mut self, hash: u64, text: &str) {
        if self.told.insert(hash) {
            eprintln!("lane path: program {hash:016x} goes to the wave model: {text}");
        }
    }
}

fn compile(
    wanted: &Numbered,
    binary: &ShaderBinary,
    doubles: bool,
    cache: bool,
) -> Result<Compiled, String> {
    let mut binary = wanted.1.binary(binary);
    binary.registers.doubles = doubles;
    let module = compile_lane(&binary).map_err(|error| error.to_string())?;
    let mut hasher = DefaultHasher::new();
    wanted.hash(&mut hasher);
    let key = hasher.finish();
    super::shader_dump::dump(key, "lane", module.words_to_validate());
    if let Ok(cut) = module.cut() {
        super::shader_dump::dump(key, "lane-first", &cut.first);
        super::shader_dump::dump(key, "lane-second", &cut.second);
    }
    let reach = cache.then(|| module.constant_reach().into_boxed_slice());
    Ok(Compiled { module, key, reach })
}

impl DispatchState {
    /// Runs the dispatch on the lane path: true once it has run (or is recorded to run),
    /// false when the lane path refuses it (the caller goes on to the wave model).
    pub(super) fn lane(
        &mut self,
        key: &Key,
        binary: &ShaderBinary,
        groups: [u32; 3],
        (memory, recorder, before): super::live_reads::With<'_>,
        hash: u64,
    ) -> Result<bool, Error> {
        dispatch_cost::path(Path::Lane);
        // No put-off write lands for this: the device reads only the dispatch's ranges, and
        // those that reach one of them land before it is recorded (`land_reached`).
        let Some(sections) = memory.sections_for(0, 0) else {
            self.lane
                .tell(hash, "guest memory isn't kept as sections here");
            return Ok(false);
        };
        let DispatchState {
            context,
            compute,
            texels,
            lane,
            runner,
            wave_bank,
            flight,
            ..
        } = self;
        let runner = match runner {
            Some(runner) => runner,
            empty => {
                let (bank, flight) = (wave_bank.clone(), Arc::clone(flight));
                empty.insert(WaveRunner::create(Arc::clone(context), bank, flight)?)
            }
        };
        // As the program last ran (its descriptors are checked against it), or planning; then
        // compiled for the T#s' words and the untyped loads' formats, then for the texel
        // numbers (`compute_lane_for.rs`).
        let mut wanted = lane.last.get(key).cloned().unwrap_or_default();
        let doubles = context.supported.doubles;
        for _ in 0..=COMPILES {
            let numbered = (*key, wanted.clone());
            let compiled = lane.modules.entry(numbered.clone());
            let build = || compile(&numbered, binary, doubles, reach::enabled());
            let compiled = compiled.or_insert_with(build);
            let entry = match compiled {
                Ok(entry) => entry,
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
            let module = &entry.module;
            let gds = match uses_gds(module) {
                true => {
                    if compute.is_none() {
                        *compute = Some(Compute::create(Arc::clone(context))?);
                    }
                    let made = || Error::Driver("the compute objects were not made".into());
                    Some(compute.as_mut().ok_or_else(made)?.gds_buffer()?)
                }
                false => None,
            };
            let group = match super::compute_lane_cut::wanted(module, groups) {
                Some(cut) => {
                    if compute.is_none() {
                        *compute = Some(Compute::create(Arc::clone(context))?);
                    }
                    let made = || Error::Driver("the compute objects were not made".into());
                    let compute = compute.as_mut().ok_or_else(made)?;
                    Some(compute.group_memory(cut.bytes(groups))?)
                }
                None => None,
            };
            let run = LaneRun {
                module,
                key: entry.key,
                user: &binary.registers.user_sgprs,
                groups,
                gds,
                group,
                compiled: &wanted,
            };
            let images = !module.resources().images.is_empty();
            // With images it may store to any of them: the draws that read live go first.
            let mut device = match images || !module.resources().built_images.is_empty() {
                true => {
                    let _device = dispatch_cost::scope(Part::Device);
                    before(None).and_then(|()| recorder.device()).map(Some)?
                }
                false => None,
            };
            let (parts, device) = ((&mut *runner, &mut *texels), device.as_deref_mut());
            let guest = (memory, sections);
            let reach = entry.reach.as_deref();
            match run_with_reach(parts, &run, guest, device, &mut *before, reach)? {
                Lane::Ran { gpu, .. } => {
                    super::compute_lane_times::add(hash, gpu);
                    lane.last.insert(*key, wanted);
                    return Ok(true);
                }
                Lane::Again(found) => {
                    dispatch_cost::again();
                    wanted = found;
                }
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
