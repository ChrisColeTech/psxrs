#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{COMPILES, LaneRun, LaneState, ShaderBinary};
use crate::services::renderer::compute_lane_run::descriptors;
use os::{GuestAccess, RegistryError};
use shader::{DispatchMemory, DispatchSize, ImageShape, OtherWork, Work};

#[path = "compute_lane_checks.rs"]
mod checks;
#[cfg(target_os = "macos")]
#[path = "compute_lane_device.rs"]
mod device;
#[path = "compute_lane_reach.rs"]
mod reach;

#[allow(dead_code)]
#[path = "../../../../../shader/tests/support/wave_images.rs"]
mod images;
#[allow(dead_code)]
#[path = "../../../../../shader/tests/support/lane_programs.rs"]
mod lane;

const TABLE: u64 = 0x2000_0000;
const TEXTURE: u64 = 0x3000_0000;
const RESOURCES: u32 = 14 << 1;

struct Memory(Vec<u8>);

impl GuestAccess for Memory {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let offset = at.checked_sub(TABLE).and_then(|n| usize::try_from(n).ok());
        let tail = offset.and_then(|i| self.0.get(i..));
        let source = tail.and_then(|s| s.get(..bytes.len()));
        bytes.copy_from_slice(source.ok_or_else(|| RegistryError::new("test", "T#", "missing"))?);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("binding must not write memory")
    }
}

#[derive(Clone, Copy, Debug)]
enum Source {
    S0,
    S4,
    Table,
    Short,
}

fn program(source: Source, kind: u32, address: u64) -> (ShaderBinary, Memory) {
    let mut texture = images::texture(address);
    texture[2] = 63; // one row of 64, valid for both shapes
    texture[3] = (texture[3] & 0x0fff_ffff) | (kind << 28);
    let mut code = images::image_program(&images::LOAD);
    code[0] = 0x3602_00bf; // v1 = lane & 63
    code[1] = 0x2c04_0086; // v2 = lane >> 6
    let mut user = vec![0; 14];
    let mut table = Vec::new();
    let output = [0x1000_0000, 0, 0x1000, 0x0002_4fac];
    user[..4].copy_from_slice(&output);
    match source {
        Source::S0 => {
            user[..8].copy_from_slice(&texture);
            user[8..12].copy_from_slice(&output);
            code[3] = 0x0000_0401; // image_load from s[0:7]
            code[6] = 0x8002_0403; // buffer_store_dwordx4 through s[8:11]
        }
        Source::S4 => user[4..12].copy_from_slice(&texture),
        Source::Short => {
            user[4..8].copy_from_slice(&texture[..4]);
            code[2] |= 1 << 15; // r128: four descriptor words
        }
        Source::Table => {
            user[4] = TABLE as u32;
            table.extend(texture.into_iter().flat_map(u32::to_le_bytes));
            code[3] = 0x0004_0401; // image_load from s[16:23]
            // s_load_dwordx8 s[16:23], s[4:5], 0; s_waitcnt lgkmcnt(0)
            code.splice(0..0, [0xc0c8_0500, 0xbf8c_007f]);
        }
    }
    (
        lane::binary(&code, user, RESOURCES, [64, 1, 1]),
        Memory(table),
    )
}

#[derive(Debug, PartialEq)]
struct Selected {
    shape: ImageShape,
    key: u64,
    spirv: Vec<u32>,
    descriptor: [u32; 8],
}

// One code number per fixture. Stop at the real CPU binding check: these
// floating-point loads have no image stores, samplers or integer texels.
fn select(
    state: &mut LaneState,
    binary: &ShaderBinary,
    memory: &Memory,
) -> Result<Selected, String> {
    let key = (1, binary.registers.workgroup_size, RESOURCES);
    let user = &binary.registers.user_sgprs;
    let mut wanted = state.last.get(&key).cloned().unwrap_or_default();
    let mut read = |at| {
        let mut bytes = [0; 4];
        memory.read(at, &mut bytes).ok()?;
        Some(u32::from_le_bytes(bytes))
    };
    for _ in 0..=COMPILES {
        let entry = match state.module(key, &wanted, binary, false) {
            Err(_) if wanted.tables.is_none() => {
                wanted = wanted.unassumed();
                continue;
            }
            Ok(entry) => entry,
            Err(error) => return Err(error.to_owned()),
        };
        let run = LaneRun {
            module: entry,
            key: entry.key,
            user,
            groups: [1; 3],
            gds: None,
            group: None,
            compiled: &wanted,
        };
        let mut probe = crate::services::measured::dispatch_cost::resolve::Lane::start();
        let (bindings, again) = descriptors(&run, memory, &mut read, &mut probe)?;
        if let Some(next) = again {
            wanted = next;
            continue;
        }
        let others = OtherWork {
            same_queue: Work::Known(Vec::new()),
            other_queues: Work::Known(Vec::new()),
            gpu_copies: Work::Known(Vec::new()),
            cpu: Work::Known(Vec::new()),
        };
        let dispatch = DispatchMemory {
            first_group: [0; 3],
            size: DispatchSize::Groups(run.groups),
            user_data: user,
            bindings: &bindings,
            others: &others,
        };
        let inputs = entry
            .shader
            .lane_inputs(&dispatch, &mut read)
            .map_err(|e| e.to_string())?;
        assert_eq!(inputs.images.len(), 1);
        let selected = Selected {
            shape: inputs.resources.images[0].shape,
            key: entry.key,
            spirv: inputs.spirv.to_vec(),
            descriptor: inputs.images[0].1,
        };
        state.last.insert(key, wanted);
        return Ok(selected);
    }
    Err("planning exhausted".into())
}

fn sequence(source: Source, kinds: [u32; 3]) {
    let mut state = LaneState::default();
    let mut selected = Vec::new();
    for kind in kinds {
        let (binary, memory) = program(source, kind, TEXTURE);
        let fresh = select(&mut LaneState::default(), &binary, &memory).expect("fresh");
        let shape = ImageShape::of_type(kind).unwrap();
        assert_eq!(fresh.shape, shape);
        assert_eq!(fresh.descriptor[3] >> 28, kind);
        checks::validate(&fresh.spirv);
        let hit = select(&mut state, &binary, &memory).expect("reused");
        assert_eq!(hit, fresh);
        selected.push(hit);
    }
    assert_ne!(selected[0].spirv, selected[1].spirv);
    assert_ne!(selected[0].key, selected[1].key);
    assert_eq!(selected[0], selected[2]);
    assert_eq!(state.modules.len(), 3, "one plan and two bound variants");
    let spans = match source {
        Source::S0 => vec![(0, 8)],
        Source::S4 => vec![(4, 12)],
        Source::Short => vec![(4, 8)],
        Source::Table => Vec::new(),
    };
    assert_eq!(state.direct[&(1, [64, 1, 1], RESOURCES)], spans);
}

#[test]
fn direct_s0_matches_fresh() {
    sequence(Source::S0, [9, 8, 9]);
}

#[test]
fn direct_s4_matches_fresh() {
    sequence(Source::S4, [9, 8, 9]);
}

#[test]
fn reverse_order_matches_fresh() {
    sequence(Source::S4, [8, 9, 8]);
}

#[test]
fn indirect_matches_fresh() {
    sequence(Source::Table, [9, 8, 9]);
}

#[test]
fn short_matches_fresh() {
    sequence(Source::Short, [9, 8, 9]);
}

#[test]
fn address_changes_rebind_without_compiling() {
    for source in [Source::S0, Source::S4, Source::Table] {
        let mut state = LaneState::default();
        let (binary, memory) = program(source, 9, TEXTURE);
        let first = select(&mut state, &binary, &memory).unwrap();
        let before = state.modules.len();
        let (binary, memory) = program(source, 9, TEXTURE + 0x1000);
        let second = select(&mut state, &binary, &memory).unwrap();
        assert_ne!(first.descriptor[0], second.descriptor[0]);
        assert_eq!(first.key, second.key);
        assert_eq!(first.spirv, second.spirv);
        assert_eq!(state.modules.len(), before);
    }
}

#[test]
fn invalid_type_cannot_poison_a_later_valid_image() {
    let mut state = LaneState::default();
    let (invalid, memory) = program(Source::S0, 14, TEXTURE);
    let error = select(&mut state, &invalid, &memory).unwrap_err();
    assert!(error.contains("type 14"), "{error}");
    let (valid, memory) = program(Source::S0, 9, TEXTURE);
    assert!(select(&mut state, &valid, &memory).is_ok());
}
