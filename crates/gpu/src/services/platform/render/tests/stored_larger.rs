//! A dispatch that stores through a T# larger than the drawn target at its address
//! (`stored_larger.rs`; inFAMOUS First Light's lighting dispatch, wave GFX2-FL): the target
//! becomes one of the T#'s size, holding zeros and what the dispatch stored. Opt-in
//! (`PSXRS_VULKAN=1`).

use super::super::super::super::requests::{AT, RED, SIDE, device, draw};
use super::{MODULE, run, stores, texture};
use crate::services::platform::Compute;

/// A store of one level through a T# of `side` x `side` texels over the target at `AT`.
fn stores_side(side: u32) -> crate::services::platform::DispatchImage {
    let (mut image, mut words) = (stores(0), texture(0));
    (words.width, words.height) = (side, side);
    (words.base_level, words.last_level, words.levels) = (0, 0, 1);
    (image.key.extent.width, image.key.extent.height) = (side, side);
    (image.key.levels, image.view.levels) = (1, (0, 1));
    image.target = Some(words);
    image
}

#[test]
fn a_store_through_a_larger_texture_makes_the_target_that_size() {
    let Some(mut device) = device() else { return };
    device.draw(&draw((AT, SIDE), RED, SIDE)).expect("drawn");
    let mut compute = Compute::create(device.context.clone()).expect("compute");
    let side = SIDE * 2;
    device
        .dispatch(&mut compute, run(MODULE), &[stores_side(side)])
        .expect("the store");
    let spec = device.targets.get(&AT).expect("the target").spec;
    assert_eq!((spec.width, spec.height), (side, side), "the T#'s size");
    let taken = device.take_target(AT).expect("taken").expect("a target");
    assert_eq!(taken.len(), (side * side * 4) as usize);
    assert_eq!(taken[..4], [255, 0, 0, 255], "the stored texel");
    assert!(taken[4..].iter().all(|byte| *byte == 0), "the rest is new");
}

#[test]
fn a_store_through_a_texture_of_the_targets_size_keeps_what_was_drawn() {
    let Some(mut device) = device() else { return };
    let green = [0.0, 1.0, 0.0, 1.0];
    device.draw(&draw((AT, SIDE), green, SIDE)).expect("drawn");
    let mut compute = Compute::create(device.context.clone()).expect("compute");
    device
        .dispatch(&mut compute, run(MODULE), &[stores_side(SIDE)])
        .expect("the store");
    let taken = device.take_target(AT).expect("taken").expect("a target");
    assert_eq!(taken.len(), (SIDE * SIDE * 4) as usize);
    assert_eq!(taken[..4], [255, 0, 0, 255], "the stored texel");
    assert!(taken[4..].chunks(4).all(|it| it == [0, 255, 0, 255]));
}
