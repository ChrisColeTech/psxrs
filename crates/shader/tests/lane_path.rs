//! The lane path (docs/waves/W1c.md): gfx7 compute programs compile one lane per invocation
//! and validate, their cross-lane reads on subgroups; a dispatch's inputs are resolved without
//! the checked path's proofs, so one the check refuses for an overlap still binds; and the
//! descriptors a record reads are named. The device runs are in `gpu`'s `lane_path.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DescriptorKind, DispatchMemory, DispatchSize, OtherWork, WordPath, Work, compile_lane,
    dispatch_reads,
};
use support::lane_programs::{CROSS_GROUP, CROSS_LANE, LOAD_ADD, RESOURCES, binary};
use support::wave_images::{GATHER4_LZ, IMAGE_RESOURCES, LOAD, LOAD_MIP, SAMPLE_LZ, image_program};
use support::wave_programs::buffer;

const AT: u64 = 0x1000_0000;

fn nothing() -> OtherWork {
    OtherWork {
        same_queue: Work::Known(Vec::new()),
        other_queues: Work::Known(Vec::new()),
        gpu_copies: Work::Known(Vec::new()),
        cpu: Work::Known(Vec::new()),
    }
}

#[test]
fn the_cross_lane_reads_of_two_waves_compile_on_subgroups() {
    let binary = binary(&CROSS_LANE, buffer(AT, 0x800), RESOURCES, CROSS_GROUP);
    let module = compile_lane(&binary).expect("compiles");
    let words = module.words_to_validate();
    support::spirv_val(words);
    // OpGroupNonUniformBallot (339) and OpControlBarrier (224): each half's ballot, met.
    let has = |op: u32| {
        words
            .iter()
            .any(|word| word & 0xffff == op && word >> 16 >= 4)
    };
    assert!(has(339) && has(224));
}

#[test]
fn a_dispatch_the_check_refuses_for_an_overlap_binds_on_the_lane_path() {
    // Both V#s name the same 256 bytes: the store's range overlaps the load's.
    let mut user = buffer(AT, 0x100);
    user.extend(buffer(AT, 0x100));
    let binary = binary(&LOAD_ADD, user.clone(), RESOURCES, [64, 1, 1]);
    let module = compile_lane(&binary).expect("compiles");
    support::spirv_val(module.words_to_validate());
    let mut read = |_| None;
    let bindings = module.buffer_memory(&user, &mut read).expect("memory");
    let others = nothing();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1, 1, 1]),
        user_data: &user,
        bindings: &bindings,
        others: &others,
    };
    let refusal = module.check(&dispatch, &mut read).expect_err("an overlap");
    println!("the check: {refusal}");
    let inputs = module.lane_inputs(&dispatch, &mut read).expect("binds");
    assert_eq!(inputs.buffers.len(), 2);
    assert_eq!(inputs.memory.len(), 2);
    assert!(inputs.memory.iter().all(|it| it.range.address == AT));
    assert!(inputs.memory.iter().all(|it| it.range.bytes == 0x100));
    assert_eq!(inputs.groups, [1, 1, 1]);
}

#[test]
fn image_reads_compile_on_the_lane_path() {
    for read in [&LOAD[..], &LOAD_MIP, &SAMPLE_LZ, &GATHER4_LZ] {
        let mut user = buffer(AT, 0x1000);
        user.extend(support::wave_images::texture(AT + 0x1_0000));
        user.extend(support::wave_images::sampler());
        let binary = binary(&image_program(read), user, IMAGE_RESOURCES, [64, 1, 1]);
        let module = compile_lane(&binary).expect("compiles");
        assert_eq!(module.resources().images.len(), 1);
        support::spirv_val(module.words_to_validate());
    }
}

#[test]
fn a_records_descriptors_are_named_without_translating() {
    let binary = binary(
        &image_program(&SAMPLE_LZ),
        Vec::new(),
        IMAGE_RESOURCES,
        [64, 1, 1],
    );
    let reads = dispatch_reads(&binary, IMAGE_RESOURCES).expect("reads");
    let named = |kind, register| {
        let path = Some(WordPath::user_data(register));
        reads.iter().any(|it| it.kind == kind && it.path == path)
    };
    assert!(named(DescriptorKind::Image { short: false }, 4));
    assert!(named(DescriptorKind::Sampler, 12));
    assert!(named(DescriptorKind::Buffer, 0));
    assert_eq!(reads.len(), 3);
}

#[test]
fn the_lane_path_takes_gfx7_compute_only() {
    let mut binary = binary(&LOAD_ADD, buffer(AT, 0x100), RESOURCES, [64, 1, 1]);
    binary.generation = shader::Generation::Gfx10;
    let refusal = compile_lane(&binary).expect_err("gfx10");
    assert!(refusal.to_string().contains("gfx7 compute programs only"));
}
