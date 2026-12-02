use ash::vk;

use super::index_range;

/// The two passes this replaces, kept here as the reference.
fn two_passes(bytes: &[u8], kind: vk::IndexType) -> Option<(u32, u32)> {
    let size = if kind == vk::IndexType::UINT32 { 4 } else { 2 };
    let value = |index: &[u8]| {
        let place = index.iter().rev();
        place.fold(0u32, |value, byte| value << 8 | u32::from(*byte))
    };
    let values = || bytes.chunks_exact(size).map(value);
    values().min().zip(values().max())
}

/// The one pass answers as the two did, for both widths, every length up to a few indices
/// past a trailing part, the extremes, and none at all.
#[test]
fn one_pass_finds_the_same_least_and_greatest() {
    let mut state = 0x2545_f491_u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state.to_le_bytes()[0]
    };
    let random: Vec<u8> = (0..4099).map(|_| next()).collect();
    let extremes = [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0xff, 0xff];
    for kind in [vk::IndexType::UINT16, vk::IndexType::UINT32] {
        for length in 0..random.len() {
            let bytes = &random[..length];
            assert_eq!(
                index_range(bytes, kind),
                two_passes(bytes, kind),
                "{length}"
            );
        }
        for length in 0..=extremes.len() {
            let bytes = &extremes[..length];
            assert_eq!(
                index_range(bytes, kind),
                two_passes(bytes, kind),
                "{length}"
            );
        }
    }
    assert_eq!(index_range(&[], vk::IndexType::UINT16), None);
}
