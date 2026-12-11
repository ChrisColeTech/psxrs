#![allow(clippy::expect_used)]

use ash::vk::Format as F;
use shader::store_order::{STORE_IN_ORDER, STORE_ONE, STORE_ZERO};

use super::store_order;
use crate::model::descriptors::Texture;

/// Selects red, green, blue, alpha; and blue, green, red, alpha (First Light's T# over its
/// `16_16_16_16` float scene target, word 3 `0x94e00f2e`).
const IN_ORDER: u32 = 0xfac;
const BLUE_FIRST: u32 = 0xf2e;

/// A 64 x 64 T# of data format `data`, number type `number` and channel `selects`.
fn texture(data: u32, number: u32, selects: u32) -> Texture {
    Texture::from_words([
        0x100,
        data << 20 | number << 26,
        63 | 63 << 14,
        selects,
        0,
        0,
        0,
        0,
    ])
}

/// The lighting dispatch's store: the program's red goes to the image's third component, as
/// a draw that samples the target through the same T# reads it from there. Before the order
/// existed the store was made in order and the scene's red and blue changed places.
#[test]
fn a_blue_first_t_sharp_over_a_plain_float_target_stores_red_third() {
    let half = texture(12, 7, BLUE_FIRST);
    let order = store_order(&half, Some(F::R16G16B16A16_SFLOAT)).expect("an order");
    assert_eq!(order, [2, 1, 0, 3]);
    let plain = texture(12, 7, IN_ORDER);
    let order = store_order(&plain, Some(F::R16G16B16A16_SFLOAT)).expect("an order");
    assert_eq!(order, STORE_IN_ORDER);
}

/// A blue-first device format already keeps a swapped target's bytes in the console's order:
/// the same T# over it stores in order, as its sampled view reads in order.
#[test]
fn a_blue_first_t_sharp_over_a_blue_first_target_stores_in_order() {
    let bytes = texture(10, 0, BLUE_FIRST);
    let order = store_order(&bytes, Some(F::B8G8R8A8_UNORM)).expect("an order");
    assert_eq!(order, STORE_IN_ORDER);
    // And a T# in memory order over it finds red third.
    let bytes = texture(10, 0, IN_ORDER);
    let order = store_order(&bytes, Some(F::B8G8R8A8_UNORM)).expect("an order");
    assert_eq!(order, [2, 1, 0, 3]);
}

/// An image that is no render target is laid out as its memory is: the T#'s own selects.
#[test]
fn an_image_over_no_target_takes_the_t_sharps_selects() {
    let half = texture(12, 7, BLUE_FIRST);
    assert_eq!(store_order(&half, None).expect("an order"), [2, 1, 0, 3]);
    // Red, then constant 0, 0 and 1: what a one-channel T# often selects.
    let one = texture(4, 7, 4 | 1 << 9);
    let order = store_order(&one, None).expect("an order");
    assert_eq!(order, [0, STORE_ZERO, STORE_ZERO, STORE_ONE]);
}

#[test]
fn a_select_with_no_meaning_is_refused_by_name() {
    let odd = texture(12, 7, 2);
    let error = store_order(&odd, None).expect_err("select 2 is none");
    assert!(error.to_string().contains("channel select 2"), "{error}");
}
