//! A deferred image-lane dispatch must see a draw that finished before it, and must not be
//! waited for. A dispatch that stores an image still waits, so its write-back sees the store
//! (`lane_path_images`).
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use os::sections::{GuestSection, GuestSections};
use os::{GuestAccess, RegistryError};
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::render::requests;
use crate::services::platform::{Context, RenderDevice, WaveFlight, WaveRunner};
use crate::services::renderer::compute_lane_run::{COMPILES, Lane, LaneFor, LaneRun, run_lane};
use crate::services::renderer::wave_texels::TexelCache;

const BUFFER: u64 = 0x1000_0000;
const TARGET: u64 = 0x8000_0000;
const SIDE: u32 = 8;
const BYTES: u64 = 2 << 20;
const PAGE: usize = 0x4000;

/// `image_sample_lz` of the target at (0.75, 0.5), then `buffer_store_dwordx4` of that color.
const SAMPLE: [u32; 10] = [
    0x7e08_02ff,
    0x3f40_0000, // v4 = 0.75
    0x7e0a_02f0, // v5 = 0.5
    0xf09c_0f00,
    0x0061_0004, // sample_lz v[0:3], v[4:5], s[4:11], s[12:15]
    0xbf8c_0f70,
    0x7e08_0280,
    0xe078_1000, // buffer_store_dwordx4 v[0:3], v4, s[0:3], 0 offen
    0x8000_0004,
    0xbf81_0000,
];

struct Memory {
    words: Vec<AtomicU32>,
    first: usize,
}

impl Memory {
    fn new() -> Self {
        let words: Vec<_> = (0..(BYTES as usize + PAGE) / 4)
            .map(|_| AtomicU32::new(0))
            .collect();
        let start = words.as_ptr() as usize;
        let first = (start.next_multiple_of(PAGE) - start) / 4;
        Self { words, first }
    }

    fn read4(&self) -> [u32; 4] {
        let words = &self.words[self.first..self.first + 4];
        [0, 1, 2, 3].map(|index| words[index].load(Ordering::Relaxed))
    }
}

impl GuestSections for Memory {
    fn generation(&self) -> u64 {
        0
    }

    fn live(&self) -> Vec<GuestSection> {
        vec![GuestSection {
            address: BUFFER,
            size: BYTES,
            offset: 0,
            serial: 0,
        }]
    }

    fn open(&self, _section: &GuestSection) -> Result<u64, String> {
        Ok(self.words[self.first..].as_ptr() as u64)
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let outside = || RegistryError::new("test", "access", format!("{address:#x}"));
        let at = address.checked_sub(BUFFER).ok_or_else(outside)? as usize;
        for (index, byte) in bytes.iter_mut().enumerate() {
            let word = self.words[self.first..]
                .get((at + index) / 4)
                .ok_or_else(outside)?;
            *byte = word.load(Ordering::Relaxed).to_le_bytes()[(at + index) % 4];
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        panic!("the sampled target is the device's image")
    }

    fn sections(&self) -> Option<&dyn GuestSections> {
        Some(self)
    }
}

fn texture() -> [u32; 8] {
    [
        (TARGET >> 8) as u32,
        10 << 20,
        (SIDE - 1) | (SIDE - 1) << 14,
        0xfac | 9 << 28,
        (SIDE - 1) << 13,
        0,
        0,
        0,
    ]
}

fn binary() -> ShaderBinary {
    let mut user = vec![BUFFER as u32, 0, 16, 0x0002_4fac];
    user.extend(texture());
    user.extend([2 | 2 << 3 | 2 << 6, 0, 0, 0]);
    let mut registers = ShaderRegisters::compute(user);
    registers.workgroup_size = [1; 3];
    ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: SAMPLE.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

#[test]
fn a_deferred_image_lane_sees_the_drawn_color_without_waiting() {
    sample_drawn(|device, request| device.draw(request).expect("draw red"));
}

/// The draw is only recorded when the dispatch comes: its batch is sent ahead of the
/// dispatch and not waited for, and the dispatch still samples what it drew.
#[test]
fn a_dispatch_after_recorded_draws_sends_them_without_waiting() {
    let device = sample_drawn(|device, request| {
        device.record_overlapped(request).expect("record red");
        assert!(!device.sent_unwaited(), "the draw is recorded, not sent");
    });
    if let Some(device) = device {
        assert!(
            device.sent_unwaited(),
            "the dispatch sent the draws without a wait"
        );
    }
}

/// Draws red into the target (`draw`), then a deferred lane dispatch samples it, and the
/// sample is red once the lane is settled. The device, when there is one.
fn sample_drawn(
    draw: impl FnOnce(&mut RenderDevice, &crate::services::renderer::request::DrawRequest),
) -> Option<RenderDevice> {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        eprintln!("lane fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return None;
    }
    let memory = Memory::new();
    let context = Arc::new(Context::create_selected().expect("device"));
    let mut device = RenderDevice::create(&context).expect("render device");
    let flight = Arc::new(WaveFlight::default());
    let mut runner = WaveRunner::create(Arc::clone(&context), None, flight).expect("wave runner");
    let request = requests::draw((TARGET, SIDE), [1.0, 0.0, 0.0, 1.0], SIDE);
    draw(&mut device, &request);
    let mut binary = binary();
    binary.registers.rounds_each_operation = context.rounds_each_operation;
    let mut wanted = LaneFor::default();
    let mut cache = TexelCache::default();
    let mut ran = None;
    for pass in 0..COMPILES as u64 {
        let module = match shader::compile_lane(&wanted.binary(&binary)) {
            Ok(module) => module,
            Err(_) if wanted.tables.is_none() => {
                wanted = wanted.unassumed();
                continue;
            }
            Err(error) => panic!("compile lane: {error}"),
        };
        let run = LaneRun {
            module: &module,
            key: pass,
            user: &binary.registers.user_sgprs,
            groups: [1, 1, 1],
            gds: None,
            compiled: &wanted,
        };
        match run_lane(
            (&mut runner, &mut cache),
            &run,
            (&memory, &memory),
            Some(&mut device),
            &mut |_| Ok(()),
        )
        .expect("run lane")
        {
            Lane::Ran { gpu, images, .. } => {
                ran = Some((gpu, images));
                break;
            }
            Lane::Again(found) => wanted = found,
            Lane::Refused(text) => panic!("lane refused: {text}"),
        }
    }
    let (gpu, images) = ran.expect("the lane dispatch ran");
    assert_eq!(images, 1, "the target is bound");
    assert!(
        gpu.is_none(),
        "a sample of a drawn target is not waited for"
    );
    runner.settle().expect("settle");
    let color = memory.read4().map(f32::from_bits);
    for (found, expected) in color.into_iter().zip([1.0, 0.0, 0.0, 1.0]) {
        assert!((found - expected).abs() < 1e-3, "sampled {color:?}");
    }
    Some(device)
}
