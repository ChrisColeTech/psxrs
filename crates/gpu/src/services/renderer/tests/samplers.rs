#![allow(clippy::expect_used)]

use ash::vk::Filter;

use super::sampler;
use crate::model::descriptors::Sampler;

fn words(ratio: u32, magnify: u32, minify: u32) -> Sampler {
    Sampler::from_words([ratio << 9, 0xfff << 12, magnify << 20 | minify << 22, 0])
}

/// Either anisotropic filter turns anisotropy on, at the S#'s ratio, and keeps its point or
/// bilinear half; the ratio means nothing without one, and one past 16 to one is refused.
#[test]
fn an_anisotropic_sampler_takes_its_ratio() {
    for (ratio, samples) in [(0, 1.0), (1, 2.0), (2, 4.0), (3, 8.0), (4, 16.0)] {
        let both = sampler(&words(ratio, 3, 3)).expect("bilinear");
        assert_eq!(both.anisotropy, Some(samples), "ratio {ratio}");
        assert_eq!(
            (both.magnify, both.minify),
            (Filter::LINEAR, Filter::LINEAR)
        );
    }
    let minifying = sampler(&words(2, 1, 2)).expect("minifying only");
    assert_eq!(minifying.anisotropy, Some(4.0));
    assert_eq!(
        (minifying.magnify, minifying.minify),
        (Filter::LINEAR, Filter::NEAREST)
    );
    let magnifying = sampler(&words(3, 2, 0)).expect("magnifying only");
    assert_eq!(magnifying.anisotropy, Some(8.0));
    assert_eq!(sampler(&words(7, 1, 1)).expect("none").anisotropy, None);
    let error = sampler(&words(5, 3, 3)).err().expect("refused");
    assert!(error.to_string().contains("anisotropy ratio 5"), "{error}");
}
