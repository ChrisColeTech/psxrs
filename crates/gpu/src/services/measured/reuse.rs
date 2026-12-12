//! How often a draw or a dispatch used what an earlier one worked out (docs/waves/
//! FLWIN-DRAW.md): a dispatch's kept program, a draw stage's kept load. Counted always (one
//! relaxed add a use), printed with the progress lines and reset by each line. Copied
//! buffers' reuses are the watch-check line's "buffer uses ... skipped".

use std::sync::atomic::{AtomicU64, Ordering};

/// Uses, then reuses, of each kind.
static PROGRAMS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static STAGES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

fn count(counts: &[AtomicU64; 2], kept: bool) {
    counts[0].fetch_add(1, Ordering::Relaxed);
    if kept {
        counts[1].fetch_add(1, Ordering::Relaxed);
    }
}

/// A dispatch found its program and number kept (`kept`), or loaded and numbered it.
pub(crate) fn program(kept: bool) {
    count(&PROGRAMS, kept);
}

/// A draw's stage was the last one's, reused (`kept`), or loaded.
pub(crate) fn stage(kept: bool) {
    count(&STAGES, kept);
}

fn taken(counts: &[AtomicU64; 2]) -> (u64, u64) {
    let [uses, kept] = counts.each_ref().map(|it| it.swap(0, Ordering::Relaxed));
    (uses, kept)
}

fn share(kept: u64, uses: u64) -> f64 {
    match uses {
        0 => 0.0,
        _ => kept as f64 * 100.0 / uses as f64,
    }
}

/// The reuse line since the last one; none when nothing was used.
pub(super) fn line() -> Option<String> {
    text(taken(&STAGES), taken(&PROGRAMS))
}

fn text((stages, kept_stages): (u64, u64), (programs, kept): (u64, u64)) -> Option<String> {
    (programs + stages > 0).then(|| {
        format!(
            "reuse: {stages} draw stages, {kept_stages} reused ({:.1}%); \
             {programs} dispatch programs, {kept} kept ({:.1}%)",
            share(kept_stages, stages),
            share(kept, programs)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn the_line_gives_uses_and_reuses_with_their_share() {
        let line = text((1, 1), (2, 1)).expect("a line");
        assert!(line.contains("1 draw stages, 1 reused (100.0%)"), "{line}");
        assert!(
            line.contains("2 dispatch programs, 1 kept (50.0%)"),
            "{line}"
        );
        assert_eq!(text((0, 0), (0, 0)), None);
        assert!(text((4, 0), (0, 0)).is_some_and(|it| it.contains("(0.0%)")));
    }
}
