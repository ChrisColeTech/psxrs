//! The wave model (docs/waves/M7.md §12): the two shapes of side finding #11
//! (`support/wave_programs.rs`) compile as one 64-lane wave in two subgroups of 32 and
//! validate; the device test (`crates/gpu/tests/wave_model.rs`) runs them and checks the 64
//! lanes' results. A program with an instruction the model has no rule for is refused by name.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::compile_wave;
use support::wave_images::{
    GATHER4_LZ, IMAGE_RESOURCES, LOAD, LOAD_MIP, SAMPLE, SAMPLE_LZ, image_program,
};
use support::wave_programs::{
    LOOP_RESOURCES, SAME_ADDRESS, STORE_RESOURCES, UNEVEN_LOOP, buffer, program,
};

#[test]
fn divergent_same_address_stores_compile_as_one_wave_of_two_subgroups() {
    let binary = program(&SAME_ADDRESS, buffer(0x1000_0000, 0x1000));
    let module = compile_wave(&binary, STORE_RESOURCES).expect("compiles");
    assert_eq!(module.invocations(), 64);
    assert!(!module.uses_gds);
    support::spirv_val(&module.spirv);
}

#[test]
fn an_uneven_loop_reading_the_other_half_through_lds_compiles() {
    let binary = program(&UNEVEN_LOOP, buffer(0x1000_0000, 0x1000));
    let module = compile_wave(&binary, LOOP_RESOURCES).expect("compiles");
    assert_eq!(module.invocations(), 64);
    // The LDS's 512 bytes, then the exchange words and the wave's states.
    assert!(module.shared_bytes >= 512);
    support::spirv_val(&module.spirv);
}

#[test]
fn the_sgprs_are_workgroup_words_only_where_they_fit_beside_the_lds() {
    // Each half's 104 SGPRs, 832 bytes a wave (M7.md §29.3).
    let sgpr_bytes = 2 * 104 * 4;
    let binary = program(&UNEVEN_LOOP, buffer(0x1000_0000, 0x1000));
    let small = compile_wave(&binary, LOOP_RESOURCES).expect("compiles");
    assert!(small.shared_bytes >= 512 + sgpr_bytes);
    // 32 KiB of LDS (64 blocks of 512 bytes) leaves no room: the SGPRs are each
    // invocation's own, and the module still validates.
    let whole = LOOP_RESOURCES & !(0x1ff << 15) | 64 << 15;
    let large = compile_wave(&binary, whole).expect("compiles");
    assert!(large.shared_bytes >= 32 << 10);
    assert!(large.shared_bytes - (32 << 10) < small.shared_bytes - 512 - sgpr_bytes + 4);
    support::spirv_val(&large.spirv);
}

#[test]
fn the_console_results_the_device_test_checks() {
    let stores = support::wave_programs::same_address_expected();
    assert_eq!(&stores[..3], &[63, 39, 0]);
    let sums = support::wave_programs::uneven_loop_expected();
    // Lane 0 loops once and reads lane 32's 32; lane 35 loops four times.
    assert_eq!(sums[0], 32);
    assert_eq!(sums.len(), 64);
}

#[test]
fn a_program_with_no_rule_is_refused_by_name() {
    // `image_sample` takes its level from derivatives, which a compute wave has no rule for.
    let words = image_program(&SAMPLE);
    let refusal = compile_wave(&program(&words, vec![0; 16]), IMAGE_RESOURCES).err();
    let text = refusal.map(|error| error.to_string()).unwrap_or_default();
    assert!(text.contains("image_sample at byte"), "{text}");
    assert!(text.contains("wave model"), "{text}");
}

/// Each read the two titles make compiles, binds the T# in s[4:11] (and the S# in s[12:15]
/// for a sample or a gather) at binding 4 (and 5), and validates.
#[test]
fn image_loads_samples_and_gathers_compile_with_their_bindings() {
    let user = vec![0; 16];
    for (read, sampled) in [
        (&LOAD[..], false),
        (&LOAD_MIP[..], false),
        (&SAMPLE_LZ[..], true),
        (&GATHER4_LZ[..], true),
    ] {
        let binary = program(&image_program(read), user.clone());
        let module = compile_wave(&binary, IMAGE_RESOURCES).expect("compiles");
        assert_eq!(module.images.len(), 1);
        let image = &module.images[0];
        assert_eq!((image.binding, image.texture.register), (4, 4));
        assert!(image.texture.hops.is_empty());
        assert_eq!(
            image.sampler.as_ref().map(|it| it.register),
            sampled.then_some(12)
        );
        support::spirv_val(&module.spirv);
    }
}

/// An image whose T# says integer texels, or another shape than the instruction's, compiles
/// from what the descriptor says: the integer component type (a fetch or a sample of it), and
/// the cube's six faces as layers with a third coordinate (M7.md §14.2/§14.3).
#[test]
fn integer_texels_and_a_cubes_shape_compile_from_their_descriptors() {
    for read in [&LOAD[..], &SAMPLE_LZ[..], &GATHER4_LZ[..]] {
        let mut binary = program(&image_program(read), vec![0; 16]);
        binary.registers.texel_numbers = vec![(4, shader::TexelNumber::Unsigned)];
        let module = compile_wave(&binary, IMAGE_RESOURCES).expect("compiles");
        assert_eq!(module.images[0].number, shader::TexelNumber::Unsigned);
        support::spirv_val(&module.spirv);

        let mut binary = program(&image_program(read), vec![0; 16]);
        binary.registers.image_shapes = vec![(4, shader::ImageShape::Layers)];
        let module = compile_wave(&binary, IMAGE_RESOURCES).expect("compiles");
        assert_eq!(module.images[0].shape, shader::ImageShape::Layers);
        support::spirv_val(&module.spirv);
    }
}

/// A T# the program loads behind a user-data pointer is named by that path; one it computes
/// is refused by name.
#[test]
fn a_loaded_t_sharp_is_named_by_its_path_and_a_computed_one_is_refused() {
    // `s_load_dwordx8 s[4:11], s[0:1], 0x10`, then a load through it.
    let mut words = vec![0xc0c2_0110];
    words.extend(image_program(&LOAD));
    let module = compile_wave(&program(&words, vec![0; 16]), IMAGE_RESOURCES).expect("compiles");
    assert_eq!(module.images[0].texture.register, 0);
    assert_eq!(module.images[0].texture.hops, vec![0x10]);
    // `s_and_b32 s7, s7, 0x0fffffff` makes the T#'s last word.
    let mut words = vec![0x8707_ff07, 0x0fff_ffff];
    words.extend(image_program(&LOAD));
    let refusal = compile_wave(&program(&words, vec![0; 16]), IMAGE_RESOURCES).err();
    let text = refusal.map(|error| error.to_string()).unwrap_or_default();
    assert!(
        text.contains("image_load at byte") && text.contains("T# or S#"),
        "{text}"
    );
}
