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

use super::compute_lane_for::{COMPILES, TYPE_FIELD, direct_images};
use super::compute_lane_run::{Lane, LaneFor, LaneRun, run_lane, trace, uses_gds};
use super::compute_state::{DispatchState, Key};
use crate::model::Error;
use crate::services::platform::{Compute, WaveRunner};

const SWITCH: &str = "PSXRS_DIAG_WAVE_MODEL";

/// Whether the lane path is on: unless the wave model is forced (read once).
pub(super) fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var(SWITCH).is_ok_and(|it| it != "0"))
}

// Direct T# types follow the fixed path order for this program. Planning
// assumes 2D; each subsequent lookup must use the current dispatch's types.
type Numbered = (Key, LaneFor, Vec<Option<u32>>);
type Module = (DispatchModule, u64);
type Compiled = Result<Module, String>;
type Lookup<'a> = Result<&'a Module, &'a str>;

/// The lane modules, by program, state and texel numbers, each with its pipeline's key.
#[derive(Default)]
pub(super) struct LaneState {
    modules: HashMap<Numbered, Compiled>,
    direct: HashMap<Key, Vec<(usize, usize)>>,
    /// What each program last ran compiled for: its next dispatch starts there, not planning.
    last: HashMap<Key, LaneFor>,
    told: HashSet<u64>,
}

impl LaneState {
    fn module(&mut self, key: Key, want: &LaneFor, bin: &ShaderBinary, fp64: bool) -> Lookup<'_> {
        let user = &bin.registers.user_sgprs;
        let mut types = Vec::new();
        if want.tables.is_some() {
            let paths = self.direct.get(&key).map(Vec::as_slice);
            trace::lookup(paths, user);
            let paths = paths.ok_or("unresolved lane image paths")?;
            let kind = |&(a, b): &(usize, usize)| user.get(a..b).map(|w| w[3] & TYPE_FIELD);
            types.extend(paths.iter().map(kind));
        }
        self.modules
            .entry((key, want.clone(), types))
            .or_insert_with_key(|numbered| {
                let result = compile(numbered, bin, fp64);
                let plan = result.as_ref().ok().map(|p| &p.0);
                if want.tables.is_none()
                    && let Some(paths) = direct_images(plan, bin, key.2)
                {
                    self.direct.insert(key, paths);
                }
                result
            })
            .as_ref()
            .inspect(|(module, key)| trace::selected(module, *key))
            .map_err(String::as_str)
    }

    fn tell(&mut self, hash: u64, text: &str) {
        trace::refused();
        if self.told.insert(hash) {
            eprintln!("lane path: program {hash:016x} goes to the wave model: {text}");
        }
    }
}

fn compile(wanted: &Numbered, binary: &ShaderBinary, doubles: bool) -> Compiled {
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
    Ok((module, key))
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
        let _proof = self.wave_bank.as_ref().and_then(|b| b.proof.begin(hash));
        // No put-off write lands for this: the device reads only the dispatch's ranges, and
        // those that reach one of them land before it is recorded (`land_reached`).
        let Some(sections) = memory.sections_for(0, 0) else {
            self.lane
                .tell(hash, "guest memory isn't kept as sections here");
            return Ok(false);
        };
        let (context, compute, texels) = (&self.context, &mut self.compute, &mut self.texels);
        let (lane, runner) = (&mut self.lane, &mut self.runner);
        let runner = match runner {
            Some(runner) => runner,
            empty => {
                let (bank, flight) = (self.wave_bank.clone(), Arc::clone(&self.flight));
                empty.insert(WaveRunner::create(Arc::clone(context), bank, flight)?)
            }
        };
        // Recheck the last specialization, or start with a planning compile.
        let mut wanted = lane.last.get(key).cloned().unwrap_or_default();
        let doubles = context.supported.doubles;
        for _ in 0..=COMPILES {
            let (module, module_key) = match lane.module(*key, &wanted, binary, doubles) {
                Ok((module, module_key)) => (module, *module_key),
                // A planning compile its 2D images refuse: compiled for no T# assumed instead.
                Err(_) if wanted.tables.is_none() => {
                    wanted = wanted.unassumed();
                    continue;
                }
                Err(refusal) => {
                    let text = refusal.to_owned();
                    lane.tell(hash, &text);
                    return Ok(false);
                }
            };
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
                key: module_key,
                user: &binary.registers.user_sgprs,
                groups,
                gds,
                group,
                compiled: &wanted,
            };
            let images = !module.resources().images.is_empty();
            // With images it may store to any of them: the draws that read live go first.
            let mut device = match images || !module.resources().built_images.is_empty() {
                true => before(None).and_then(|()| recorder.device()).map(Some)?,
                false => None,
            };
            let (parts, device) = ((&mut *runner, &mut *texels), device.as_deref_mut());
            match run_lane(parts, &run, (memory, sections), device, &mut *before)? {
                Lane::Ran { gpu, .. } => {
                    trace::recorded();
                    super::compute_lane_times::add(hash, gpu);
                    lane.last.insert(*key, wanted);
                    return Ok(true);
                }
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

#[cfg(test)]
#[path = "tests/compute_lane.rs"]
mod tests;
