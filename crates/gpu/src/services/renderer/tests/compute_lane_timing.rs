//! Repeated CPU work only; no timing threshold in the test.

use std::hint::black_box;
use std::mem::{size_of, size_of_val};
use std::time::Instant;

use super::{GROUP, LaneFor, LaneModule, LaneState, Memory, Module, Probe, TABLE, Walk};
use super::{buffer, descriptors, lane, loads, run};
use shader::{BoundMemory, DispatchModule, ShaderBinary};

const BATCH: usize = 16384;

/// Eight distinct table V#s plus a direct output. Sum the loaded dwords.
fn many() -> ShaderBinary {
    let mut user = buffer(0x1000, 4096).to_vec();
    user.resize(14, 0);
    user[12] = TABLE as u32;
    let mut words = vec![0x7e02_0280];
    for i in 0..8 {
        words.extend([
            0xc088_0d00 + (i << 17) + i * 4,
            0xbf8c_007f,
            0xe030_0008,
            0x8004_0300 + (i << 16),
            0xbf8c_0f70,
            0x4a02_0303,
        ]);
    }
    words.extend([0x3404_0082, 0xe070_1000, 0x8000_0102, 0xbf81_0000]);
    lane::binary(&words, user, super::super::RESOURCES, GROUP)
}

fn batch(module: &impl LaneModule, lists: &[Vec<BoundMemory>]) -> f64 {
    let start = Instant::now();
    for i in 0..BATCH {
        let list = black_box(lists[i % lists.len()].as_slice());
        black_box(black_box(module).known_dwords(list));
    }
    start.elapsed().as_secs_f64() * 1e9 / BATCH as f64
}

fn measure(count: u32, distinct: usize, resources: u32, binary: ShaderBinary) {
    let mut state = LaneState::default();
    let key = (0, GROUP, resources);
    let entry = state
        .module(key, &LaneFor::default(), &binary, false)
        .unwrap();
    let shader = &entry.shader;
    let reach = shader.constant_reach();
    assert_eq!(reach.len(), distinct);
    let mut table = Vec::new();
    for i in 0..8 {
        table.extend(buffer(0x4000 + i * 4096, 4096));
    }
    let mut read = |a| table.get(((a - TABLE) / 4) as usize).copied();
    let user = &binary.registers.user_sgprs;
    let live = shader.buffer_memory(user, &mut read).unwrap();
    let lists = [0, 3, 11, 12, 23, 24, 4096, u64::MAX].map(|bytes| {
        let mut list = live.clone();
        list.reverse();
        for bound in &mut list {
            bound.range.bytes = bytes;
        }
        assert_eq!(entry.known_dwords(&list), shader.known_dwords(&list));
        list
    });
    if cfg!(debug_assertions) || entry.reach().is_none() {
        return;
    }
    let start = Instant::now();
    for _ in 0..BATCH {
        black_box(black_box(shader).constant_reach().into_boxed_slice());
    }
    let cold = start.elapsed().as_secs_f64() * 1e9 / BATCH as f64;
    let pair = || [batch(shader, &lists), batch(entry, &lists)];
    pair();
    let mut times = [[0.0; 2]; 8];
    for (round, sample) in times.iter_mut().enumerate() {
        if round % 2 == 0 {
            *sample = pair();
        } else {
            sample[1] = batch(entry, &lists);
            sample[0] = batch(shader, &lists);
        }
    }
    println!(
        "reach-cost loads={count} ir={} live={} payload={} cold={cold:.2} \
         scan={:.2?} reuse={:.2?} result={}/{}",
        shader.program().values.len(),
        live.len(),
        size_of_val(entry.reach().unwrap()),
        times.map(|t| t[0]),
        times.map(|t| t[1]),
        size_of::<Result<Module, String>>(),
        size_of::<Result<(DispatchModule, u64), String>>()
    );
}

#[test]
fn interleaved_lengths() {
    for count in [0, 1, 4, 32, 128] {
        measure(count, count.min(2) as usize, 24, loads(count));
    }
    measure(8, 8, super::super::RESOURCES, many());
}

/// Include a real warm typed lookup and descriptor checks up to (not including) lane_inputs.
/// Both arms use the same map; the control takes the standalone scan from the selected entry.
#[test]
fn interleaved_warm_descriptors() {
    for count in [1, 128] {
        let mut walk = Walk::default();
        let key = (1, GROUP, 24);
        let binary = loads(count);
        let memory = Memory(Vec::new());
        let ready = walk.select(key, &binary, &memory).unwrap();
        let held = &ready.variant;
        let user = &binary.registers.user_sgprs;
        let state = &mut walk.state;
        let entry = state.module(key, held, &binary, false).unwrap();
        if cfg!(debug_assertions) || entry.reach().is_none() {
            continue;
        }
        let mut time = |cached| {
            let start = Instant::now();
            for _ in 0..BATCH {
                let bin = black_box(&binary);
                let entry = state.module(key, black_box(held), bin, false).unwrap();
                let mut probe = Probe::start();
                let result = if cached {
                    let run = run(entry, entry.key, user, held);
                    descriptors(&run, &memory, &mut |_| None, &mut probe)
                } else {
                    let run = run(&entry.shader, entry.key, user, held);
                    descriptors(&run, &memory, &mut |_| None, &mut probe)
                };
                let (_, next) = black_box(result.unwrap());
                assert!(next.is_none());
            }
            start.elapsed().as_secs_f64() * 1e9 / BATCH as f64
        };
        time(false);
        time(true);
        let mut times = [[0.0; 2]; 8];
        for (i, sample) in times.iter_mut().enumerate() {
            for index in [i % 2, 1 - i % 2] {
                sample[index] = time(index == 1);
            }
        }
        println!(
            "reach-cost warm={count} scan={:.2?} reuse={:.2?}",
            times.map(|t| t[0]),
            times.map(|t| t[1])
        );
    }
}
