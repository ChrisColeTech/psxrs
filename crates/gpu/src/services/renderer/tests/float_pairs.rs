#![allow(clippy::expect_used)]

use ash::vk::{self, FormatFeatureFlags as Features};

use super::{FORMAT, FloatPairs, NEEDED};
use crate::model::descriptors::{Sampler, Texture};
use crate::model::draw_state::ColorTarget;
use crate::services::renderer::request::{Bound, StageRequest, TargetSpec};
use crate::services::renderer::{formats, samplers};

const AT: u64 = 0x99_7760_0000;
const SIDE: u32 = 3072;
const LINEAR: Features = Features::SAMPLED_IMAGE_FILTER_LINEAR;

fn all() -> Features {
    NEEDED
        .into_iter()
        .fold(Features::empty(), |all, it| all | it)
}

fn spec(format: vk::Format) -> TargetSpec {
    TargetSpec {
        address: AT,
        width: SIDE,
        height: SIDE,
        format,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    }
}

/// A T# of the whole target, in tile mode 14.
fn whole() -> Texture {
    Texture::from_words([
        (AT >> 8) as u32,
        (AT >> 40) as u32 | 11 << 20 | 7 << 26,
        (SIDE - 1) | (SIDE - 1) << 14,
        0xfac | 14 << 20 | 9 << 28,
        (SIDE - 1) << 13,
        0,
        0,
        0,
    ])
}

/// A stage that samples the target through the T#, with these filter bits in its S#.
fn stage(texture: Texture, filters: u32) -> StageRequest {
    let sampler = Sampler::from_words([0x92, 0, filters, 0]);
    let sampler = samplers::sampler(&sampler).expect("a sampler");
    StageRequest {
        spirv: Vec::new().into(),
        bound: vec![
            (0, Bound::Target(texture.address, texture)),
            (1, Bound::Sampler(sampler)),
        ],
        trace: None,
    }
}

fn used(features: Features) -> FloatPairs {
    let mut pairs = FloatPairs::new(features);
    let noted = pairs.note(spec(FORMAT), Some(14), true);
    noted.expect("the first draw");
    pairs
}

#[test]
fn only_swap_0_of_the_two_float_format_is_a_target() {
    let target = |number_type, component_swap| ColorTarget {
        address: AT,
        pitch: SIDE,
        height: SIDE,
        format: 11,
        number_type,
        component_swap,
        tile_mode: Some(14),
    };
    let found = formats::color(&target(7, 0)).expect("a format");
    assert_eq!(found, vk::Format::R32G32_SFLOAT);
    for (number, swap) in [(7, 1), (7, 2), (7, 3), (4, 0), (5, 0)] {
        let error = formats::color(&target(number, swap)).expect_err("refused");
        let part = format!("data format 11, number type {number}, component swap {swap}");
        assert!(error.to_string().contains(&part), "{error}");
    }
}

#[test]
fn a_texture_over_the_target_must_show_its_own_texels() {
    let pairs = used(all());
    let check = |texture| pairs.sampled(&stage(texture, 0));
    assert_eq!(whole().address, AT);
    check(whole()).expect("the whole target");
    let change = |edit: fn(&mut Texture)| {
        let mut texture = whole();
        edit(&mut texture);
        texture
    };
    let part = change(|it| (it.width, it.height) = (1920, 1080));
    check(part).expect("a part of it");
    let edits: [fn(&mut Texture); 14] = [
        |it| it.data_format = 12,
        |it| it.number_format = 4,
        |it| it.kind = 13,
        |it| it.tile_mode = 10,
        |it| it.base_level = 1,
        |it| it.last_level = 1,
        |it| it.least_level = 1,
        |it| it.base_layer = 1,
        |it| it.padded = true,
        |it| it.neo = true,
        |it| it.pitch = SIDE - 8,
        |it| it.pitch = SIDE + 8,
        |it| it.width = SIDE + 1,
        |it| it.height = SIDE + 1,
    ];
    for (index, edit) in edits.into_iter().enumerate() {
        let texture = change(edit);
        let error = check(texture).expect_err("refused").to_string();
        for part in [format!("{texture:?} over it"), format!("at {AT:#x}")] {
            assert!(error.contains(&part), "edit {index}: {error}");
        }
        // A good draw before it changes nothing, and a good one after it still works.
        check(whole()).expect("the whole target again");
    }
}

/// A target that holds texels can't be drawn into in another tile mode, but a draw that
/// writes no channel may name one, and changes nothing. One that holds none may change.
#[test]
fn a_target_keeps_the_tile_mode_of_its_texels() {
    let sampled = |pairs: &FloatPairs| pairs.sampled(&stage(whole(), 0));
    let mut pairs = used(all());
    for mode in [Some(10), None] {
        let error = pairs.note(spec(FORMAT), mode, true).expect_err("refused");
        let part = format!("tile modes (Some(14), {mode:?}), old and new, at {AT:#x}");
        assert!(error.to_string().contains(&part), "{error}");
        let nothing = pairs.note(spec(FORMAT), mode, false);
        nothing.expect("nothing is written");
        sampled(&pairs).expect("still tile mode 14");
    }
    let mut pairs = FloatPairs::new(all());
    for (mode, written) in [(Some(10), false), (None, true)] {
        let noted = pairs.note(spec(FORMAT), mode, written);
        noted.expect("it holds no texels yet");
        assert!(sampled(&pairs).is_err(), "{mode:?} isn't tile mode 14");
    }
}

/// Another size, pitch or format is a new target, and is compared as the new one. An address
/// is checked only while it holds a target of two floats.
#[test]
fn an_address_holds_the_last_target_drawn_there() {
    let sampled = |pairs: &FloatPairs| pairs.sampled(&stage(whole(), 0));
    let edits: [fn(&mut TargetSpec); 2] = [|it| it.width += 8, |it| it.height -= 8];
    for edit in edits {
        let mut pairs = used(all());
        let mut other = spec(FORMAT);
        edit(&mut other);
        let noted = pairs.note(other, Some(10), true);
        noted.expect("a new target, in any tile mode");
        assert!(sampled(&pairs).is_err(), "{other:?}");
        let noted = pairs.note(spec(FORMAT), Some(14), true);
        noted.expect("the first one, made anew");
        sampled(&pairs).expect("its own texels");
    }
    for format in [vk::Format::R32_SFLOAT, vk::Format::D32_SFLOAT] {
        let mut pairs = used(all());
        let noted = pairs.note(spec(format), Some(10), true);
        noted.expect("another format");
        let mut other = whole();
        other.data_format = 4;
        let found = pairs.sampled(&stage(other, 0));
        assert!(found.is_ok(), "{format:?} is checked as before");
    }
}

/// A draw handed to the binding thread checks its textures against the targets as they were
/// at its packet: a later draw's note doesn't reach the map it holds.
#[test]
fn a_draws_targets_are_the_ones_before_it_whatever_later_draws_note() {
    let mut pairs = used(all());
    let held = pairs.now();
    let mut other = spec(FORMAT);
    other.width += 8;
    pairs.note(other, Some(10), true).expect("a new target");
    assert!(pairs.sampled(&stage(whole(), 0)).is_err(), "the new target");
    held.sampled(&stage(whole(), 0))
        .expect("the target before it");
}

#[test]
fn a_missing_device_feature_is_refused_by_name() {
    used(all()).drawn().expect("every feature");
    for feature in NEEDED {
        let error = used(all() & !feature).drawn().expect_err("refused");
        let part = format!("this device has no {feature:?} for R32G32_SFLOAT");
        assert!(error.to_string().contains(&part), "{error}");
    }
    // Blending needs one more, and only a blended draw needs it.
    used(all()).blended(false).expect("not blended");
    let blend = Features::COLOR_ATTACHMENT_BLEND;
    used(all() | blend)
        .blended(true)
        .expect("the device blends it");
    let error = used(all()).blended(true).expect_err("refused").to_string();
    assert!(
        error.contains("no COLOR_ATTACHMENT_BLEND for R32G32_SFLOAT"),
        "{error}"
    );
}

/// Point filters need nothing more. Any filter of a sampler needs the feature, whichever of
/// magnifying, minifying, anisotropy and levels it is for.
#[test]
fn a_filter_needs_the_device_to_filter() {
    let (magnify, minify, mip, anisotropic) = (1 << 20, 1 << 22, 2 << 26, 2 << 20);
    let with = used(all() | LINEAR);
    let without = used(all());
    for filters in [0, 1 << 26] {
        let stage = stage(whole(), filters);
        without.sampled(&stage).expect("point filters");
    }
    for filters in [magnify, minify, mip, anisotropic] {
        let stage = stage(whole(), filters);
        with.sampled(&stage).expect("the device filters");
        let error = without.sampled(&stage).expect_err("refused").to_string();
        assert!(error.contains("SAMPLED_IMAGE_FILTER_LINEAR"), "{error}");
        // Without a texture over a target of two floats, nothing is checked.
        FloatPairs::new(Features::empty())
            .sampled(&stage)
            .expect("another target");
    }
}
