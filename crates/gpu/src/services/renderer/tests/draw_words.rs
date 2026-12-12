#![allow(clippy::expect_used)]

//! A T#'s set-up kept across draws (FLWIN-DRAW D6): an equal T# read as an equal shape is
//! the set-up worked out for it, equal to working it out again; a T# that differs in any field,
//! or another shape, is worked out for itself.

use shader::ImageShape;

use super::DrawWords;
use crate::model::descriptors::Texture;
use crate::services::renderer::bound::set_up;

const AT: u64 = 0x1_0000;

/// A linear `side` by `side` T# of 32-bit texels at `AT`.
fn linear(side: u32) -> Texture {
    Texture::from_words([
        (AT >> 8) as u32,
        (AT >> 40) as u32 | 10 << 20,
        (side - 1) | (side - 1) << 14,
        0xfac | 9 << 28,
        (side - 1) << 13,
        0,
        0,
        0,
    ])
}

#[test]
fn an_equal_t_sharp_is_its_kept_set_up_and_any_other_its_own() {
    let mut words = DrawWords::default();
    let shape = ImageShape::Plane;
    let fresh = set_up(&linear(8), shape).expect("a set-up");
    let kept = words.set_up(&linear(8), shape).expect("a set-up");
    words.clear();
    let again = words.set_up(&linear(8), shape).expect("a set-up");
    for one in [kept, again] {
        assert_eq!((one.0, one.2), (fresh.0, fresh.2));
        let (view, wanted) = (one.1, fresh.1);
        let same =
            (view.kind, view.levels, view.layers) == (wanted.kind, wanted.levels, wanted.layers);
        assert!(same, "{view:?}");
    }
    let wider = words.set_up(&linear(16), shape).expect("a set-up");
    let wider_fresh = set_up(&linear(16), shape).expect("a set-up");
    assert_eq!((wider.0, wider.2), (wider_fresh.0, wider_fresh.2));
    assert_ne!(wider.0, fresh.0, "another size is its own set-up");
    assert_eq!(words.set_ups.len(), 2);
}
