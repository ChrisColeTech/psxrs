//! Gfx7 lane dispatch (docs/16 §6.1): refusals fall back to wave, then checked execution.
//! Diagnostic PSXRS_DIAG_WAVE_MODEL forces wave unless unset or `0`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use shader::ShaderBinary;

use self::compiled::{Module, compile};
use super::compute_lane_for::{COMPILES, TYPE_FIELD, direct_images};
use super::compute_lane_run::{Lane, LaneFor, LaneRun, run_lane, trace, uses_gds};
use super::compute_state::{DispatchState, Key};
use crate::model::Error;
use crate::services::measured::dispatch_cost::{self, Part, Path};
use crate::services::platform::{Compute, WaveRunner};

pub(super) mod compiled;

pub(super) fn wanted() -> bool {
    const SWITCH: &str = "PSXRS_DIAG_WAVE_MODEL";
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var(SWITCH).is_ok_and(|it| it != "0"))
}

// Direct T# types follow the fixed path order for this program. Planning
// assumes 2D; each subsequent lookup must use the current dispatch's types.
type Numbered = (Key, LaneFor, Vec<Option<u32>>);
type Compiled = Result<Module, String>;
type Lookup<'a> = Result<&'a Module, &'a str>;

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
                let plan = result.as_ref().ok().map(|entry| &entry.shader);
                if want.tables.is_none()
                    && let Some(paths) = direct_images(plan, bin, key.2)
                {
                    self.direct.insert(key, paths);
                }
                result
            })
            .as_ref()
            .inspect(|entry| trace::selected(&entry.shader, entry.key))
            .map_err(String::as_str)
    }

    fn tell(&mut self, hash: u64, text: &str) {
        trace::refused();
        if self.told.insert(hash) {
            eprintln!("lane path: program {hash:016x} goes to the wave model: {text}");
        }
    }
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
        dispatch_cost::path(Path::Lane);
        // `land_reached` lands writes to the dispatch's ranges before recording.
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
            let entry = match lane.module(*key, &wanted, binary, doubles) {
                Ok(entry) => entry,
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
            let module = &entry.shader;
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
                module: entry,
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
            match run_lane(parts, &run, (memory, sections), device, &mut *before)? {
                Lane::Ran { gpu, .. } => {
                    trace::recorded();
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

#[cfg(test)]
#[path = "tests/compute_lane.rs"]
mod tests;
