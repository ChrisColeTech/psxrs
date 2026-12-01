//! How a voice's channels reach a destination of another width when its port has no matrix:
//! mono reaches both stereo channels at -3 dB, stereo folds to mono at -3 dB a side, equal
//! widths pass straight through. reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/
//! engine.rs:186-246` (the library's default map, of which this carries the mono and stereo
//! rows; wider sources onto narrower destinations are refused by name where they are used).

const HALF_POWER: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The level of source channel `source` (of `sources`) into destination channel `target`
/// (of `targets`); None for a pair of widths this map does not carry.
pub(crate) fn level(sources: usize, source: usize, targets: usize, target: usize) -> Option<f32> {
    let same = |left: usize, right: usize| if left == right { 1.0 } else { 0.0 };
    match (sources, targets) {
        (from, to) if from == to => Some(same(source, target)),
        (1, 2) | (2, 1) => Some(HALF_POWER),
        // mono is the centre of 5.1 and 7.1; stereo their front pair
        (1, 6 | 8) => Some(same(target, 2)),
        (2, 6 | 8) => Some(same(source, target)),
        _ => None,
    }
}
