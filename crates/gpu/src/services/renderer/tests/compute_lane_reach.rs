//! Exercise the renderer lookup and both descriptor checks. Stop before queue work.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use super::super::compiled::{LaneModule, VISITS};
use super::super::{Key, LaneFor, Module};
use super::{COMPILES, LaneRun, LaneState, Memory, ShaderBinary, TABLE, lane};
use crate::services::measured::dispatch_cost::resolve::{Lane as Probe, Step};
use crate::services::renderer::compute_lane_run::{descriptors, image_variant};
use os::{GuestAccess, RegistryError};
use shader::{BoundMemory, DispatchMemory, DispatchSize, OtherWork, Work};

#[path = "compute_lane_boundaries.rs"]
mod boundaries;
#[path = "compute_lane_combined.rs"]
mod combined;
#[path = "compute_lane_cut_reach.rs"]
mod cut;
#[path = "compute_lane_switch.rs"]
mod switch;
#[path = "compute_lane_timing.rs"]
mod timing;

const GROUP: [u32; 3] = [64, 1, 1];

fn buffer(address: u32, bytes: u32) -> [u32; 4] {
    [address, 0, bytes, 0x0002_4fac]
}

/// Accumulate loads at constant offsets and store the sum through s[8:11].
fn loads(count: u32) -> ShaderBinary {
    let user = [buffer(4096, 4096), buffer(8192, 4096), buffer(12288, 4096)].concat();
    let mut words = vec![0x7e02_0280]; // v_mov_b32 v1, 0
    for i in 0..count {
        words.extend([
            0xe030_0008 + 4 * i, // buffer_load_dword v3, off, offset:8+4*i
            0x8000_0300 | ((i % 2) << 16),
            0xbf8c_0f70, // s_waitcnt vmcnt(0)
            0x4a02_0303, // v_add_i32 v1, vcc, v3, v1
        ]);
    }
    words.extend([0x3404_0082, 0xe070_1000, 0x8002_0102, 0xbf81_0000]);
    lane::binary(&words, user, 12 << 1, GROUP)
}

struct Log<'a>(&'a Memory, Mutex<Vec<(u64, usize)>>);

impl GuestAccess for Log<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.1.lock().unwrap().push((address, bytes.len()));
        self.0.read(address, bytes)
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("read-only descriptor checks")
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Found {
    bindings: Vec<BoundMemory>,
    again: Option<LaneFor>,
    images: Vec<(u32, [u32; 8])>,
    words: Vec<u32>,
}

fn others() -> OtherWork {
    OtherWork {
        same_queue: Work::Known(Vec::new()),
        other_queues: Work::Known(Vec::new()),
        gpu_copies: Work::Known(Vec::new()),
        cpu: Work::Known(Vec::new()),
    }
}

fn attempt(run: &LaneRun<'_, impl LaneModule>, guest: &Log<'_>) -> Result<Found, String> {
    let mut read = |address| {
        let mut bytes = [0; 4];
        guest.read(address, &mut bytes).ok()?;
        Some(u32::from_le_bytes(bytes))
    };
    let mut probe = Probe::start();
    let (bindings, again) = descriptors(run, guest, &mut read, &mut probe)?;
    let mut found = Found {
        bindings,
        again,
        images: Vec::new(),
        words: Vec::new(),
    };
    if found.again.is_some() {
        return Ok(found);
    }
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups(run.groups),
        user_data: run.user,
        bindings: &found.bindings,
        others: &others(),
    };
    probe.next(Step::Inputs);
    let module = run.module.shader();
    let inputs = module
        .lane_inputs(&dispatch, &mut read)
        .map_err(|e| e.to_string())?;
    probe.next(Step::Ranges);
    found.again = image_variant(run, &inputs, None).map_err(|e| e.to_string())?;
    found.images = inputs.images;
    found.words = inputs.words;
    Ok(found)
}

fn run<'a, M>(entry: &'a M, id: u64, user: &'a [u32], held: &'a LaneFor) -> LaneRun<'a, M> {
    LaneRun {
        module: entry,
        key: id,
        user,
        groups: [1; 3],
        gds: None,
        group: None,
        compiled: held,
    }
}

#[derive(Debug, PartialEq)]
struct Ready {
    key: u64,
    variant: LaneFor,
    data: Found,
    spirv: Vec<u32>,
}

#[derive(Default)]
struct Walk {
    state: LaneState,
    reads: Vec<Vec<(u64, usize)>>,
    attempts: Vec<LaneFor>,
}

impl Walk {
    fn select(&mut self, key: Key, bin: &ShaderBinary, memory: &Memory) -> Result<Ready, String> {
        self.changing(key, bin, |_| memory)
    }

    fn changing<'a>(
        &mut self,
        key: Key,
        bin: &ShaderBinary,
        memory: impl Fn(usize) -> &'a Memory,
    ) -> Result<Ready, String> {
        self.reads.clear();
        self.attempts.clear();
        let user = &bin.registers.user_sgprs;
        let mut held = self.state.last.get(&key).cloned().unwrap_or_default();
        for i in 0..=COMPILES {
            self.attempts.push(held.clone());
            let entry = match self.state.module(key, &held, bin, false) {
                Err(_) if held.tables.is_none() => {
                    held = held.unassumed();
                    continue;
                }
                Err(error) => return Err(error.to_owned()),
                Ok(entry) => entry,
            };
            if let Some(plan) = entry.reach() {
                assert_eq!(plan, entry.shader.constant_reach());
            }
            let mut guest = Log(memory(i), Mutex::default());
            let selected = run(entry, entry.key, user, &held);
            let result = attempt(&selected, &guest);
            let reads = std::mem::take(guest.1.get_mut().unwrap());
            let scan = run(&entry.shader, entry.key, user, &held);
            assert_eq!(result, attempt(&scan, &guest));
            assert_eq!(reads, guest.1.into_inner().unwrap());
            self.reads.push(reads);
            let mut data = result?;
            if let Some(next) = data.again.take() {
                held = next;
                continue;
            }
            let ready = Ready {
                key: entry.key,
                variant: held.clone(),
                data,
                spirv: entry.shader.words_to_validate().to_vec(),
            };
            self.state.last.insert(key, held);
            return Ok(ready);
        }
        Err("planning exhausted".into())
    }

    fn check_keys(&self) {
        for (numbered, result) in &self.state.modules {
            if let Ok(entry) = result {
                let mut hasher = DefaultHasher::new();
                numbered.hash(&mut hasher);
                assert_eq!(entry.key, hasher.finish());
            }
        }
    }
}
