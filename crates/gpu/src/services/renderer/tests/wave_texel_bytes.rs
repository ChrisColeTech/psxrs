//! The texel cache counts the detiled levels with the guest bytes, keeps the count as entries
//! come and go, and lets the least recently answered go past `KEPT_WAVE_TEXEL_BYTES`.

use std::sync::Arc;

use super::{Entry, TexelCache, Texture};
use crate::constants::objects::KEPT_WAVE_TEXEL_BYTES;

fn texture(page: u32) -> Texture {
    let (size, format) = (3 | 3 << 14, 0xfac | 9 << 28);
    Texture::from_words([page, 10 << 20, size, format, 3 << 13, 0, 0, 0])
}

fn entry(page: u32, raw: usize, levels: &[usize], used: u64) -> Entry {
    Entry {
        texture: texture(page),
        raw: vec![0; raw],
        levels: Arc::new(levels.iter().map(|length| vec![0; *length]).collect()),
        stamp: None,
        used,
    }
}

fn counted(cache: &TexelCache) -> usize {
    cache.entries.iter().map(Entry::bytes).sum()
}

#[test]
fn levels_count_with_the_guest_bytes() {
    let mut cache = TexelCache::default();
    cache.admit(entry(1, 64, &[64, 16, 4], 1));
    assert_eq!(cache.bytes, 64 + 84);
    cache.admit(entry(1, 32, &[32], 2));
    assert_eq!(cache.entries.len(), 1, "the same T# is replaced");
    assert_eq!(cache.bytes, 64);
    assert_eq!(cache.bytes, counted(&cache));
}

#[test]
fn past_the_limit_the_least_recently_answered_go() {
    let mut cache = TexelCache::default();
    let half = KEPT_WAVE_TEXEL_BYTES / 2;
    // Each entry's levels alone are as large as its guest bytes: counted, three entries of a
    // quarter each in guest bytes are past the limit.
    let quarter = KEPT_WAVE_TEXEL_BYTES / 4;
    cache.admit(entry(1, quarter, &[quarter], 3));
    cache.admit(entry(2, quarter, &[quarter], 1));
    assert_eq!(cache.entries.len(), 2);
    cache.admit(entry(3, quarter, &[quarter], 4));
    assert_eq!(cache.entries.len(), 2, "one went");
    let gone = cache.entries.iter().all(|it| it.texture != texture(2));
    assert!(gone, "the least recent");
    assert_eq!(cache.bytes, 2 * half);
    assert_eq!(cache.bytes, counted(&cache));
    cache.admit(entry(4, KEPT_WAVE_TEXEL_BYTES, &[1], 5));
    assert_eq!(cache.entries.len(), 1, "a lone entry stays past the limit");
    assert_eq!(cache.bytes, counted(&cache));
}
