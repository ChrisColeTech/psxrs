//! The wave model (docs/waves/M7.md §12): the two shapes of side finding #11
//! (`support/wave_programs.rs`) compile as one 64-lane wave in two subgroups of 32 and
//! validate; the device test (`crates/gpu/tests/wave_model.rs`) runs them and checks the 64
//! lanes' results. A program with an instruction the model has no rule for is refused by name.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::compile_wave;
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
    // `image_sample_lz v[0:3], v[0:1], s[0:7], s[8:11] dmask:0xf`, then `s_endpgm`.
    let words = [0xf09c_0f00, 0x0040_0000, 0xbf81_0000];
    let refusal = compile_wave(&program(&words, vec![0; 4]), STORE_RESOURCES).err();
    let text = refusal.map(|error| error.to_string()).unwrap_or_default();
    assert!(text.contains("image_sample_lz"), "{text}");
    assert!(text.contains("wave model"), "{text}");
}
