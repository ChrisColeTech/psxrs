//! The arithmetic of the DSP jobs: a real forward transform of `n` points over `n / 2` samples
//! (the rest zero), the products of spectra, and the inverse transform back to `n` samples.
//!
//! A spectrum is kept as `n / 2` bins, the first holding the two real bins (0 and `n / 2`) as
//! its two halves, every other bin `k` its complex value. The forward transform is unscaled
//! and the inverse divides by `n`, so a forward, a product and an inverse is a convolution
//! (GTA VI scales nothing for the transform: `fft`'s notes). In memory a bin is two `f32`s
//! (format 0, 8 bytes) or two IEEE half floats (format 1, 4 bytes); only these jobs read the
//! bins, never the title, so the layout within a bin is psxrs's own.

use std::collections::HashMap;
use std::f64::consts::PI;

pub(super) type Bin = (f32, f32);
type Complex = (f64, f64);

#[derive(Default)]
pub(super) struct Transforms {
    twiddles: HashMap<usize, Vec<Complex>>,
}

fn multiply(a: Complex, b: Complex) -> Complex {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

impl Transforms {
    /// An in-place radix-2 transform of a power-of-two length (inverse unscaled).
    fn transform(&mut self, data: &mut [Complex], inverse: bool) {
        let n = data.len();
        let table = self.twiddles.entry(n).or_insert_with(|| {
            let angle = |k: usize| -2.0 * PI * k as f64 / n as f64;
            (0..n / 2)
                .map(|k| (angle(k).cos(), angle(k).sin()))
                .collect()
        });
        let bits = n.trailing_zeros();
        for index in 0..n {
            let reversed = index.reverse_bits() >> (usize::BITS - bits);
            if reversed > index {
                data.swap(index, reversed);
            }
        }
        let mut half = 1;
        while half < n {
            let step = n / (2 * half);
            for start in (0..n).step_by(2 * half) {
                for k in 0..half {
                    let (re, im) = table[k * step];
                    let twiddle = if inverse { (re, -im) } else { (re, im) };
                    let odd = multiply(data[start + k + half], twiddle);
                    let even = data[start + k];
                    data[start + k] = (even.0 + odd.0, even.1 + odd.1);
                    data[start + k + half] = (even.0 - odd.0, even.1 - odd.1);
                }
            }
            half *= 2;
        }
    }

    /// The `n / 2` bins of `samples` (at most `n / 2` of them; the rest of the `n` are zero).
    pub fn forward(&mut self, n: usize, samples: &[f32]) -> Vec<Bin> {
        let mut data = vec![(0.0, 0.0); n];
        for (slot, sample) in data.iter_mut().zip(samples.iter().take(n / 2)) {
            slot.0 = f64::from(*sample);
        }
        self.transform(&mut data, false);
        let mut bins: Vec<Bin> = data[..n / 2]
            .iter()
            .map(|(re, im)| (*re as f32, *im as f32))
            .collect();
        bins[0] = (data[0].0 as f32, data[n / 2].0 as f32);
        bins
    }

    /// The `n` samples of the spectrum `bins` (`n / 2` of them), divided by `n`.
    pub fn inverse(&mut self, n: usize, bins: &[Complex]) -> Vec<f32> {
        let mut data = vec![(0.0, 0.0); n];
        data[0] = (bins[0].0, 0.0);
        data[n / 2] = (bins[0].1, 0.0);
        for k in 1..n / 2 {
            data[k] = bins[k];
            data[n - k] = (bins[k].0, -bins[k].1);
        }
        self.transform(&mut data, true);
        data.iter().map(|(re, _)| (re / n as f64) as f32).collect()
    }
}

/// `sum += x * h`, bin by bin (the first bin's halves are two real products).
pub(super) fn multiply_add(sum: &mut [Complex], x: &[Bin], h: &[Bin]) {
    let wide = |(re, im): Bin| (f64::from(re), f64::from(im));
    for (k, slot) in sum.iter_mut().enumerate() {
        let (a, b) = (wide(x[k]), wide(h[k]));
        let product = if k == 0 {
            (a.0 * b.0, a.1 * b.1)
        } else {
            multiply(a, b)
        };
        *slot = (slot.0 + product.0, slot.1 + product.1);
    }
}

/// Bytes of one bin in `format` (0: two `f32`, 1: two half floats).
pub(super) fn bin_bytes(format: u32) -> usize {
    if format == 0 { 8 } else { 4 }
}

pub(super) fn decode(format: u32, raw: &[u8]) -> Vec<Bin> {
    if format == 0 {
        let pairs = raw.as_chunks::<8>().0.iter();
        let half = |bytes: &[u8]| f32::from_le_bytes(bytes.try_into().unwrap_or([0; 4]));
        pairs
            .map(|pair| (half(&pair[..4]), half(&pair[4..])))
            .collect()
    } else {
        let pairs = raw.as_chunks::<4>().0.iter();
        let half = |low: u8, high: u8| half_to_f32(u16::from_le_bytes([low, high]));
        pairs
            .map(|pair| (half(pair[0], pair[1]), half(pair[2], pair[3])))
            .collect()
    }
}

pub(super) fn encode(format: u32, bins: &[Bin]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(bins.len() * bin_bytes(format));
    for (re, im) in bins {
        if format == 0 {
            raw.extend(re.to_le_bytes());
            raw.extend(im.to_le_bytes());
        } else {
            raw.extend(f32_to_half(*re).to_le_bytes());
            raw.extend(f32_to_half(*im).to_le_bytes());
        }
    }
    raw
}

pub(super) fn half_to_f32(half: u16) -> f32 {
    let sign = if half & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((half >> 10) & 0x1f);
    let mantissa = f32::from(half & 0x3ff);
    sign * match exponent {
        0 => mantissa * 2f32.powi(-24),
        31 if mantissa == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + mantissa / 1024.0) * 2f32.powi(exponent - 15),
    }
}

/// Rounded to the nearest half float, ties to even; too large is infinite.
pub(super) fn f32_to_half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let magnitude = value.abs();
    if magnitude.is_nan() {
        return sign | 0x7e00;
    }
    if magnitude >= 65520.0 {
        return sign | 0x7c00;
    }
    // Units of the smallest subnormal (2^-24) below 2^-14; units of the exponent's step above.
    let mut exponent = (magnitude.log2().floor() as i32).clamp(-14, 15);
    if exponent > -14 && magnitude < 2f32.powi(exponent) {
        exponent -= 1;
    } else if exponent < 15 && magnitude >= 2f32.powi(exponent + 1) {
        exponent += 1;
    }
    let unit = 2f32.powi(exponent - 10);
    let scaled = (magnitude / unit).round_ties_even() as u32;
    let (exponent, mantissa) = if scaled >= 2048 {
        (exponent + 1, scaled / 2 - 1024)
    } else if scaled >= 1024 {
        (exponent, scaled - 1024)
    } else {
        (-15, scaled)
    };
    sign | (((exponent + 15) as u16) << 10) | mantissa as u16
}
