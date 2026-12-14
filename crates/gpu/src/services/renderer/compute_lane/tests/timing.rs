//! Isolate the length step: no shader compile, descriptor construction or device in a batch.

use std::hint::black_box;
use std::mem::{size_of, size_of_val};
use std::time::Instant;

use shader::{BoundMemory, DispatchModule};

use super::{Compiled, LaneFor, bound, known_dwords, loads, pair};

const BATCH: usize = 16_384;
const ROUNDS: usize = 8;

fn batch(module: &DispatchModule, plan: Option<&[(u32, u32)]>, inputs: &[Vec<BoundMemory>]) -> f64 {
    let start = Instant::now();
    for i in 0..BATCH {
        let memory = black_box(inputs[i % inputs.len()].as_slice());
        black_box(known_dwords(black_box(module), black_box(plan), memory));
    }
    start.elapsed().as_secs_f64() * 1e9 / BATCH as f64
}

fn measure(count: u32) {
    let (_, entry) = pair(&loads(count), LaneFor::default());
    let module = &entry.module;
    let reach = entry.reach.as_deref().expect("cached");
    let inputs = [0, 3, 11, 12, 23, 24, 4096, u64::MAX].map(|bytes| {
        let mut memory = vec![bound(u32::MAX, 256)];
        let reversed = reach
            .iter()
            .rev()
            .map(|&(binding, _)| bound(binding, bytes));
        memory.extend(reversed);
        memory
    });
    for input in &inputs {
        let scan = known_dwords(module, None, input);
        assert_eq!(scan, known_dwords(module, Some(reach), input));
    }
    if cfg!(debug_assertions) {
        return;
    }
    let start = Instant::now();
    for _ in 0..BATCH {
        black_box(black_box(module).constant_reach().into_boxed_slice());
    }
    let cold = start.elapsed().as_secs_f64() * 1e9 / BATCH as f64;
    let plans = [None, Some(reach)];
    for plan in plans {
        batch(module, plan, &inputs);
    }
    let mut times = [[0.0; 2]; ROUNDS];
    for (round, pair) in times.iter_mut().enumerate() {
        for index in [round % 2, 1 - round % 2] {
            pair[index] = batch(module, plans[index], &inputs);
        }
    }
    println!(
        "loads={count} values={} held={} cold+drop={cold:.2} ns scan={:.2?} cached={:.2?}",
        module.program().values.len(),
        size_of_val(reach),
        times.map(|pair| pair[0]),
        times.map(|pair| pair[1])
    );
}

#[test]
fn lane_reach_interleaved_cpu_cost() {
    println!(
        "batch={BATCH} entry={} was={} result={} was={}",
        size_of::<Compiled>(),
        size_of::<(DispatchModule, u64)>(),
        size_of::<Result<Compiled, String>>(),
        size_of::<Result<(DispatchModule, u64), String>>()
    );
    for count in [0, 1, 4, 32, 128] {
        measure(count);
    }
}
