#![allow(clippy::expect_used, clippy::panic)]

//! The open run's copy of a read-only range bound again (`wave_lane_kept.rs`), on the device:
//! a second dispatch reading the range binds the first one's slot and reads its bytes, and a
//! dispatch after a store to the range copies it again and reads what was stored. Opt-in
//! (`PSXRS_VULKAN=1`).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use os::sections::{GuestSection, GuestSections};
use os::{GuestAccess, RegistryError};
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use crate::services::platform::owned_words::OwnedWords;
use crate::services::platform::{Context, WaveFlight, WaveRunner};
use crate::services::renderer::compute_lane_run::{COMPILES, Lane, LaneFor, LaneRun, run_lane};
use crate::services::renderer::wave_texels::TexelCache;

const BUFFER: u64 = 0x1000_0000;
const BYTES: u64 = 2 << 20;
/// The range read, and the three places its word is copied to.
const READ: u64 = BUFFER + 0x100;
const COPIES: [u64; 3] = [BUFFER + 0x200, BUFFER + 0x300, BUFFER + 0x400];

/// `buffer_load_dword v0` from s[0:3], then `buffer_store_dword v0` to s[4:7].
const COPY: [u32; 7] = [
    0xe030_0000,
    0x8000_0000,
    0xbf8c_0f70,
    0xe070_0000,
    0x8001_0000,
    0xbf8c_0f70,
    0xbf81_0000,
];
/// `buffer_store_dword` of 99 to s[0:3].
const STORE: [u32; 6] = [
    0x7e00_02ff,
    99,
    0xe070_0000,
    0x8000_0000,
    0xbf8c_0f70,
    0xbf81_0000,
];

/// One section of this process's own: opened by handle on Windows, by pointer elsewhere.
struct Memory(OwnedWords);

impl Memory {
    fn word(&self, address: u64) -> u32 {
        let words = self.0.words();
        words[((address - BUFFER) / 4) as usize].load(Ordering::Relaxed)
    }
}

impl GuestSections for Memory {
    fn generation(&self) -> u64 {
        0
    }

    fn live(&self) -> Vec<GuestSection> {
        let (address, size, offset, serial) = (BUFFER, BYTES, 0, 0);
        vec![GuestSection {
            address,
            size,
            offset,
            serial,
        }]
    }

    fn open(&self, _section: &GuestSection) -> Result<u64, String> {
        self.0.open()
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let outside = || RegistryError::new("test", "access", format!("{address:#x}"));
        let at = address.checked_sub(BUFFER).ok_or_else(outside)? as usize;
        for (index, byte) in bytes.iter_mut().enumerate() {
            let words = self.0.words();
            let word = words.get((at + index) / 4).ok_or_else(outside)?;
            *byte = word.load(Ordering::Relaxed).to_le_bytes()[(at + index) % 4];
        }
        Ok(())
    }

    fn write(&self, address: u64, _: &[u8]) -> Result<(), RegistryError> {
        panic!("the host writes no guest memory here ({address:#x})")
    }

    fn sections(&self) -> Option<&dyn GuestSections> {
        Some(self)
    }
}

/// A raw V# over 64 bytes at `address`.
fn buffer(address: u64) -> [u32; 4] {
    buffer_of(address, 64)
}

fn buffer_of(address: u64, bytes: u32) -> [u32; 4] {
    [address as u32, (address >> 32) as u32, bytes, 0x0002_4fac]
}

fn binary(code: &[u32], user: Vec<u32>) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user);
    registers.workgroup_size = [1; 3];
    ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: code.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// Records one dispatch of `binary` in the open run, not waited for.
fn dispatch(runner: &mut WaveRunner, binary: &ShaderBinary, key: u64, memory: &Memory) {
    let mut binary = binary.clone();
    binary.registers.rounds_each_operation = runner.context.rounds_each_operation;
    let (mut wanted, mut cache) = (LaneFor::default(), TexelCache::default());
    for pass in 0..COMPILES as u64 {
        let module = shader::compile_lane(&wanted.binary(&binary)).expect("compile lane");
        let user = &binary.registers.user_sgprs;
        let (key, groups, gds, compiled) = (key * 16 + pass, [1; 3], None, &wanted);
        let run = LaneRun {
            module: &module,
            key,
            user,
            groups,
            gds,
            group: None,
            compiled,
        };
        let parts = (&mut *runner, &mut cache);
        let mut before = |_: Option<&[(u64, u64)]>| Ok(());
        match run_lane(parts, &run, (memory, memory), None, &mut before).expect("run lane") {
            Lane::Ran { gpu, .. } => {
                assert!(gpu.is_none(), "recorded in the open run, not waited for");
                return;
            }
            Lane::Again(found) => wanted = found,
            Lane::Refused(text) => panic!("lane refused: {text}"),
        }
    }
    panic!("the lane dispatch did not run")
}

#[test]
fn a_kept_copy_is_read_again_and_a_store_to_its_range_is_seen_after_it() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        eprintln!("kept-copy fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return;
    }
    let memory = Memory(OwnedWords::new(BYTES, 0).expect("the test's guest memory"));
    memory.0.words()[((READ - BUFFER) / 4) as usize].store(7, Ordering::Relaxed);
    let context = Arc::new(Context::create_selected().expect("device"));
    let flight = Arc::new(WaveFlight::default());
    let mut runner = WaveRunner::create(context, None, flight).expect("wave runner");
    let copy = |to: u64| binary(&COPY, [buffer(READ), buffer(to)].concat());
    dispatch(&mut runner, &copy(COPIES[0]), 1, &memory);
    dispatch(&mut runner, &copy(COPIES[1]), 1, &memory);
    let hits = |runner: &WaveRunner| runner.lane.as_ref().map_or(0, |it| it.kept.1);
    assert_eq!(
        hits(&runner),
        1,
        "the second dispatch binds the first one's copy"
    );
    // Through another V# (32 bytes): not the kept range itself, so only the stream's record
    // of the store (`Writes::touch`) can say the copy is stale.
    let store = binary(&STORE, buffer_of(READ, 32).to_vec());
    dispatch(&mut runner, &store, 2, &memory);
    dispatch(&mut runner, &copy(COPIES[2]), 1, &memory);
    assert_eq!(
        hits(&runner),
        1,
        "after the store the range is copied again"
    );
    runner.settle().expect("settle");
    let found = COPIES.map(|at| memory.word(at));
    assert_eq!(
        found,
        [7, 7, 99],
        "each copy holds what the range held when it ran"
    );
    assert_eq!(memory.word(READ), 99);
}

/// Discrete Windows device: update one interior dword through a different V#.
/// The second load must hit scratch; the load after the store must not.
#[cfg(windows)]
#[test]
fn kept_interior_store() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        eprintln!("kept_interior_store skipped: PSXRS_VULKAN unset");
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let device = context.device_name().expect("device name");
    eprintln!("kept_interior_store pid={} {device}", std::process::id());
    const GUARD: u32 = 0xa55a_1234;
    const AT: u64 = READ + 16;
    let mut load = COPY;
    load[0] |= 16; // buffer_load_dword offset:16 within the 64-byte V#
    let copy = |to| binary(&load, [buffer(READ), buffer(to)].concat());
    let store = binary(&STORE, buffer_of(AT, 4).to_vec());
    for retire in [false, true] {
        let memory = Memory(OwnedWords::new(BYTES, GUARD).expect("guest section"));
        memory.0.words()[((AT - BUFFER) / 4) as usize].store(7, Ordering::Relaxed);
        let flight = Arc::new(WaveFlight::default());
        let mut runner = WaveRunner::create(context.clone(), None, flight.clone()).expect("runner");
        let hits = |r: &WaveRunner| r.lane.as_ref().expect("lane").kept.1;
        dispatch(&mut runner, &copy(COPIES[0]), 1, &memory);
        dispatch(&mut runner, &copy(COPIES[1]), 1, &memory);
        assert_eq!(hits(&runner), 1);
        dispatch(&mut runner, &store, 2, &memory);
        let kept = &runner.lane.as_ref().expect("lane").kept.0;
        assert!(kept.iter().any(|it| it.range.0 == READ && it.range.1 == 64));
        assert_eq!(flight.retired(), 0);
        if retire {
            runner.settle().expect("intervening retirement");
            assert_eq!(memory.word(AT), 99);
        }
        dispatch(&mut runner, &copy(COPIES[2]), 1, &memory);
        assert_eq!(hits(&runner), 1);
        assert_eq!(flight.retired(), u64::from(retire));
        runner.settle().expect("final retirement");
        assert_eq!(flight.retired(), 1 + u64::from(retire));
        let found = COPIES.map(|at| memory.word(at));
        assert_eq!(found, [7, 7, 99]);
        for base in [READ, COPIES[0], COPIES[1], COPIES[2]] {
            for at in (base..base + 64).step_by(4) {
                if at != AT && !COPIES.contains(&at) {
                    assert_eq!(memory.word(at), GUARD, "sentinel at {at:#x}");
                }
            }
        }
        assert_eq!(memory.word(AT), 99);
        eprintln!("retire={retire} hits=1 outputs={found:?} interior=99 sentinels=60");
    }
}
