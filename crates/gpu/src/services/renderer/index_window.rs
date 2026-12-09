//! **Diagnostic, never for play.** With `PSXRS_DIAG_INDEX=<hash>:<start>:<end>`, a draw that
//! runs the program `hash` (vertex or pixel) draws only its indices `[start, end)`, so a slow or
//! hanging draw can be bisected by the triangles it is in (`docs/waves/M7.md` §26). The vertex
//! range is taken again from the window's own indices.

use std::sync::OnceLock;

use ash::vk;

use super::request::StreamBytes;
use super::vertex_range::index_ends;
use crate::constants::draw_trace::{INDEX_WINDOW_ENV, POINT_SCISSOR_ENV};

/// The draw's index bytes and width, its least and greatest vertex, and the count to draw.
type Prepared = (
    Option<(StreamBytes, vk::IndexType)>,
    Option<(u32, u32)>,
    u32,
);

/// Whether a draw of these programs is cut to a one-pixel scissor
/// (`PSXRS_DIAG_POINT_SCISSOR=<hash>`): its vertex work stays and its pixel work goes, which
/// tells a vertex-bound draw from a pixel-bound one.
pub(super) fn point_scissor((vertex, pixel): (u64, u64)) -> bool {
    static ASKED: OnceLock<Option<u64>> = OnceLock::new();
    let asked = ASKED.get_or_init(|| {
        let value = std::env::var(POINT_SCISSOR_ENV).ok()?;
        u64::from_str_radix(value.trim().trim_start_matches("0x"), 16).ok()
    });
    asked.is_some_and(|hash| hash == vertex || hash == pixel)
}

/// `(hash, start, end)` as the variable gives them, read once.
fn asked() -> Option<(u64, usize, usize)> {
    static ASKED: OnceLock<Option<(u64, usize, usize)>> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let value = std::env::var(INDEX_WINDOW_ENV).ok()?;
        let mut parts = value.split(':');
        let hash = parts.next()?.trim().trim_start_matches("0x");
        let hash = u64::from_str_radix(hash, 16).ok()?;
        let start = parts.next()?.trim().parse().ok()?;
        let end = parts.next()?.trim().parse().ok()?;
        (start < end).then_some((hash, start, end))
    })
}

/// The prepared indices, narrowed to the asked window when the draw runs the asked program;
/// unchanged otherwise.
pub(super) fn narrowed((vertex, pixel): (u64, u64), prepared: Prepared) -> Prepared {
    let Some((hash, start, end)) = asked() else {
        return prepared;
    };
    let (Some((bytes, kind)), ends, count) = prepared else {
        return prepared;
    };
    if hash != vertex && hash != pixel {
        return (Some((bytes, kind)), ends, count);
    }
    let width = match kind {
        vk::IndexType::UINT32 => 4,
        _ => 2,
    };
    let whole: &[u8] = &bytes;
    let from = (start * width).min(whole.len());
    let to = (end * width).min(whole.len()).max(from);
    let window = whole[from..to].to_vec();
    let count = u32::try_from(window.len() / width).unwrap_or(0);
    let ends = index_ends(&window, kind);
    (Some((StreamBytes::Read(window), kind)), ends, count)
}
