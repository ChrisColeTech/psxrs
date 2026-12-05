//! The transforms: a real forward transform of `n / 2` samples, its inverse, products that
//! make a linear convolution, the packed first bin, and the half-float bins.

use super::super::dsp::{Transforms, decode, encode, f32_to_half, half_to_f32, multiply_add};

fn signal(count: usize, seed: u32) -> Vec<f32> {
    let mut state = seed;
    (0..count)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        })
        .collect()
}

fn widen(bins: &[(f32, f32)]) -> Vec<(f64, f64)> {
    bins.iter()
        .map(|(re, im)| (f64::from(*re), f64::from(*im)))
        .collect()
}

#[test]
fn forward_packs_the_real_bins_and_matches_the_definition() {
    let mut transforms = Transforms::default();
    let samples = signal(8, 1);
    let bins = transforms.forward(16, &samples);
    assert_eq!(bins.len(), 8);
    for (k, bin) in bins.iter().enumerate() {
        let at = |k: usize| {
            samples
                .iter()
                .enumerate()
                .fold((0.0f64, 0.0f64), |(re, im), (t, x)| {
                    let angle = -2.0 * std::f64::consts::PI * (k * t) as f64 / 16.0;
                    (
                        re + f64::from(*x) * angle.cos(),
                        im + f64::from(*x) * angle.sin(),
                    )
                })
        };
        let expected = if k == 0 { (at(0).0, at(8).0) } else { at(k) };
        assert!((f64::from(bin.0) - expected.0).abs() < 1e-5, "bin {k}");
        assert!((f64::from(bin.1) - expected.1).abs() < 1e-5, "bin {k}");
    }
}

#[test]
fn forward_then_inverse_gives_the_block_back_and_zeros_after_it() {
    let mut transforms = Transforms::default();
    let samples = signal(256, 2);
    let bins = transforms.forward(512, &samples);
    let back = transforms.inverse(512, &widen(&bins));
    for (index, value) in back.iter().enumerate() {
        let expected = samples.get(index).copied().unwrap_or(0.0);
        assert!((value - expected).abs() < 1e-5, "sample {index}");
    }
}

#[test]
fn a_product_of_spectra_is_the_linear_convolution_unscaled() {
    let mut transforms = Transforms::default();
    let (x, h) = (signal(128, 3), signal(128, 4));
    let mut sum = vec![(0.0, 0.0); 128];
    let (fx, fh) = (transforms.forward(256, &x), transforms.forward(256, &h));
    multiply_add(&mut sum, &fx, &fh);
    let result = transforms.inverse(256, &sum);
    for (index, value) in result.iter().enumerate() {
        let expected: f32 = (0..128)
            .filter(|t| index >= *t && index - t < 128)
            .map(|t| x[t] * h[index - t])
            .sum();
        assert!((value - expected).abs() < 1e-4, "sample {index}");
    }
}

#[test]
fn bins_round_trip_in_both_formats() {
    let bins = vec![(1.5, -2.25), (0.0, 65504.0), (-0.000_061_035_156, 3.0e-7)];
    assert_eq!(encode(0, &bins).len(), 24);
    assert_eq!(decode(0, &encode(0, &bins)), bins);
    let halves = encode(1, &bins);
    assert_eq!(halves.len(), 12);
    assert_eq!(&halves[..4], &[0x00, 0x3e, 0x80, 0xc0], "1.5 and -2.25");
    let back = decode(1, &halves);
    assert_eq!(back[0], (1.5, -2.25));
    assert_eq!(back[1], (0.0, 65504.0));
    assert!((back[2].0 + 0.000_061_035_156).abs() < 1e-9);
    assert!(
        (back[2].1 - 3.0e-7).abs() < 6.0e-8,
        "a subnormal: {}",
        back[2].1
    );
}

#[test]
fn halves_round_to_nearest_even_and_saturate() {
    assert_eq!(f32_to_half(1.0), 0x3c00);
    assert_eq!(f32_to_half(-2.0), 0xc000);
    assert_eq!(f32_to_half(0.0), 0);
    assert_eq!(f32_to_half(65504.0), 0x7bff);
    assert_eq!(f32_to_half(65520.0), 0x7c00, "past the largest: infinite");
    assert_eq!(
        f32_to_half(1.0 + 1.0 / 2048.0),
        0x3c00,
        "a tie goes to even"
    );
    assert_eq!(
        f32_to_half(1.0 + 3.0 / 2048.0),
        0x3c02,
        "a tie goes to even"
    );
    assert_eq!(f32_to_half(2f32.powi(-24)), 1, "the smallest subnormal");
    assert_eq!(f32_to_half(2f32.powi(-14)), 0x0400, "the smallest normal");
    assert_eq!(half_to_f32(0x7c00), f32::INFINITY);
    assert!(half_to_f32(0x7e00).is_nan());
    assert_eq!(half_to_f32(0x0001), 2f32.powi(-24));
}
