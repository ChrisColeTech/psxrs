//! Where a stored image's view keeps the program's channels (`model/store_order.rs`): the
//! order's own arithmetic, and both compute translators' modules made for one still validate.
//! What the stores leave on the device is in `gpu`'s `store_channel_order.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::store_order::{
    STORE_IN_ORDER, STORE_ONE, STORE_ZERO, store_order_word, stored_channels,
};
use shader::{compile_lane, compile_wave};
use support::lane_programs::binary;
use support::wave_images::{IMAGE_RESOURCES, LOAD, STORE_TEXEL, image_program, sampler, texture};
use support::wave_programs::{buffer, program};

const AT: u64 = 0x1000_0000;

fn user() -> Vec<u32> {
    let mut user = buffer(AT, 0x1000);
    user.extend(texture(AT + 0x1_0000));
    user.extend(sampler());
    user
}

#[test]
fn each_component_is_stored_from_the_first_channel_that_selects_it() {
    assert_eq!(
        stored_channels(STORE_IN_ORDER),
        [Some(0), Some(1), Some(2), Some(3)]
    );
    // Blue, green, red, alpha: red is stored third.
    assert_eq!(
        stored_channels([2, 1, 0, 3]),
        [Some(2), Some(1), Some(0), Some(3)]
    );
    // Two channels of one component: the first; a constant channel is stored nowhere.
    let order = [0, 0, STORE_ZERO, STORE_ONE];
    assert_eq!(stored_channels(order), [Some(0), None, None, None]);
}

#[test]
fn the_params_word_of_the_plain_order_is_zero() {
    assert_eq!(store_order_word(STORE_IN_ORDER), 0);
    let word = store_order_word([2, 1, 0, 3]);
    assert_eq!(
        word ^ u32::from_le_bytes(STORE_IN_ORDER),
        u32::from_le_bytes([2, 1, 0, 3])
    );
}

#[test]
fn a_lane_module_made_for_an_order_validates_and_differs() {
    let plain = binary(&STORE_TEXEL, user(), IMAGE_RESOURCES, [64, 1, 1]);
    let in_order = compile_lane(&plain).expect("compiles");
    let image = in_order.resources().images[0].binding;
    for order in [[2, 1, 0, 3], [0, STORE_ZERO, STORE_ZERO, STORE_ONE]] {
        let mut ordered = plain.clone();
        ordered.registers.store_orders = vec![(image, order)];
        let module = compile_lane(&ordered).expect("compiles");
        support::spirv_val(module.words_to_validate());
        assert_ne!(module.words_to_validate(), in_order.words_to_validate());
    }
    // An order listed for another binding changes nothing.
    let mut other = plain.clone();
    other.registers.store_orders = vec![(image + 7, [2, 1, 0, 3])];
    let module = compile_lane(&other).expect("compiles");
    assert_eq!(module.words_to_validate(), in_order.words_to_validate());
}

#[test]
fn a_lane_modules_sampled_read_takes_no_order() {
    let plain = binary(&image_program(&LOAD), user(), IMAGE_RESOURCES, [64, 1, 1]);
    let in_order = compile_lane(&plain).expect("compiles");
    let image = in_order.resources().images[0].binding;
    let mut ordered = plain.clone();
    ordered.registers.store_orders = vec![(image, [2, 1, 0, 3])];
    let module = compile_lane(&ordered).expect("compiles");
    support::spirv_val(module.words_to_validate());
}

/// The wave model reads its order from the params at run time: one module for any order.
#[test]
fn a_wave_modules_store_reads_its_order_and_validates() {
    let module = compile_wave(&program(&STORE_TEXEL, user()), IMAGE_RESOURCES).expect("compiles");
    support::spirv_val(&module.spirv);
}
