//! **Diagnostic, never for play.** The draw trace's settings that are asked at every draw
//! (`draw_trace.rs`): each is read from the environment once. Reading it at every draw took
//! the environment's lock and scanned it about 1,500 times a frame.

use std::sync::OnceLock;

use crate::constants::draw_trace::{BATCH_DRAWS_ENV, SKIP_PIXEL_ENV, SKIP_VERTEX_ENV};

/// The most draws one batch records: `PSXRS_DIAG_BATCH_DRAWS` when it names a positive count,
/// else the device's own limit.
pub(crate) fn batch_draws() -> usize {
    static MOST: OnceLock<usize> = OnceLock::new();
    *MOST.get_or_init(|| most(std::env::var(BATCH_DRAWS_ENV).ok().as_deref()))
}

/// The count a setting names, when it is a positive one; else the device's limit.
fn most(setting: Option<&str>) -> usize {
    let asked = setting.and_then(|count| count.parse::<usize>().ok());
    asked
        .filter(|count| *count > 0)
        .unwrap_or(crate::constants::BATCH_DRAWS)
}

/// Whether a draw with these program hashes is refused by name (`PSXRS_DIAG_SKIP_VERTEX` /
/// `PSXRS_DIAG_SKIP_PIXEL`): a comma-separated list of hex hashes.
pub(crate) fn skipped((vertex, pixel): (u64, u64)) -> bool {
    static LISTS: OnceLock<(Vec<u64>, Vec<u64>)> = OnceLock::new();
    let listed = |name: &str| hashes(&std::env::var(name).unwrap_or_default());
    let (vertices, pixels) =
        LISTS.get_or_init(|| (listed(SKIP_VERTEX_ENV), listed(SKIP_PIXEL_ENV)));
    vertices.contains(&vertex) || pixels.contains(&pixel)
}

/// The hashes of a comma-separated list, each with or without `0x`; what isn't one is left out.
fn hashes(list: &str) -> Vec<u64> {
    list.split(',')
        .filter_map(|it| u64::from_str_radix(it.trim().trim_start_matches("0x"), 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{hashes, most};

    #[test]
    fn a_batch_setting_counts_only_when_it_is_a_positive_number() {
        let device = crate::constants::BATCH_DRAWS;
        assert_eq!(most(Some("16")), 16);
        assert_eq!(most(Some("0")), device);
        assert_eq!(most(Some("many")), device);
        assert_eq!(most(None), device);
    }

    #[test]
    fn a_skip_list_names_its_hashes_and_an_empty_one_names_none() {
        assert_eq!(hashes("0x1f, 2a,,zz"), [0x1f, 0x2a]);
        assert!(hashes("").is_empty());
    }
}
