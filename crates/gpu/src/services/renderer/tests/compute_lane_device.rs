//! Exercise the renderer's actual lane path, without the wave fallback.
use super::{RESOURCES, Source, program};
use crate::services::platform::{Context, RenderDevice, WaveBank};
use crate::services::renderer::{compute_state::DispatchState, recorder::Recorder};
use crate::services::worker_pool::WorkerPool;
use os::GuestAccess;
use std::sync::Arc;

// The integration helper includes its own copy of platform's private owned_words.
#[allow(dead_code, clippy::duplicate_mod)]
#[path = "../../../../tests/support/wave_memory.rs"]
mod guest;
use guest::{GUEST, Memory, POISON, TEXTURE};

const OUT: u64 = GUEST + 0x1000;
const TABLE: u64 = GUEST + 0x8000;
const MOVED: u64 = TEXTURE + 0x10000;

fn texel(lane: u8, tag: u8) -> [u8; 4] {
    [lane * 3, tag, 255 - lane, 255]
}

fn check(memory: &Memory, tag: u8, ran: bool) {
    let words = memory.read_at(OUT - 64, 16 + 256 + 16);
    assert_eq!(words[..16], [POISON; 16]);
    assert_eq!(words[272..], [POISON; 16]);
    let output = &words[16..272];
    if !ran {
        assert_eq!(output, [POISON; 256]);
        return;
    }
    for (lane, rgba) in output.as_chunks::<4>().0.iter().enumerate() {
        let expected = texel(lane as u8, tag).map(|b| f32::from(b) / 255.0);
        for (&bits, want) in rgba.iter().zip(expected) {
            let got = f32::from_bits(bits);
            assert!((got - want).abs() < 1e-6, "lane {lane}: {got} vs {want}");
        }
    }
}

fn sequence(source: Source) {
    if !guest::enabled() {
        return;
    }
    let mut memory = Memory::new();
    let context = Arc::new(Context::create_selected().unwrap());
    let recorder = Recorder::new(RenderDevice::create(&context).unwrap()).unwrap();
    let pool = Arc::new(WorkerPool::new(0, "lane test"));
    let bank = WaveBank::new(&context, pool, None);
    let mut state = DispatchState::new(context);
    state.wave_bank = Some(Arc::clone(&bank));
    let mut keys = Vec::new();
    for (step, kind) in [9, 8, 9, 9, 14, 14, 8, 9].into_iter().enumerate() {
        let address = if step == 3 { MOVED } else { TEXTURE };
        let tag = 17 * (step as u8 + 1);
        for lane in 0..64u8 {
            let word = u32::from_le_bytes(texel(lane, tag));
            memory.put(address + 4 * u64::from(lane), word);
        }
        for i in 0..256 {
            memory.put(OUT + 4 * i, POISON);
        }
        let (mut binary, table) = program(source, kind, address);
        let user = &mut binary.registers.user_sgprs;
        user[if matches!(source, Source::S0) { 8 } else { 0 }] = OUT as u32;
        if matches!(source, Source::Table) {
            user[4] = TABLE as u32;
            memory.write(TABLE, &table.0).unwrap();
        }
        let key = (state.codes.number(&binary.code), [64, 1, 1], RESOURCES);
        let ran = state
            .lane(
                &key,
                &binary,
                [1; 3],
                (&memory, &recorder, &mut |_| Ok(())),
                1,
            )
            .unwrap();
        state.settle().unwrap();
        assert_eq!(ran, kind != 14, "{source:?} step {step}");
        check(&memory, tag, ran);
        let made = if step == 0 { 1 } else { 2 };
        assert_eq!(
            bank.line(),
            format!(
                "wave pipelines: 0 read at boot, 0 built at boot, 0 given to a dispatch, \
                 {made} made at the dispatch"
            )
        );
        let modules = &state.lane.modules;
        assert_eq!(modules.len(), 1 + made + usize::from(step >= 4));
        if !ran {
            let mut errors = modules.values().filter_map(|m| m.as_ref().err());
            assert!(errors.any(|e| e.contains("type 14")));
            continue;
        }
        let held = &state.lane.last[&key];
        let types = match source {
            Source::Table => Vec::new(),
            _ => vec![Some(kind << 28)],
        };
        let entry = modules[&(key, held.clone(), types)].as_ref().unwrap();
        let shape = shader::ImageShape::of_type(kind).unwrap();
        assert_eq!(entry.shader.resources().images[0].shape, shape);
        keys.push(entry.key);
    }
    assert_ne!(keys[0], keys[1]);
    assert_eq!(keys, [keys[0], keys[1], keys[0], keys[0], keys[1], keys[0]]);
}

#[test]
fn direct_s0() {
    sequence(Source::S0);
}

#[test]
fn direct_s4() {
    sequence(Source::S4);
}

#[test]
fn indirect() {
    sequence(Source::Table);
}
