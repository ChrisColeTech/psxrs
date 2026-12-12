//! **Diagnostic, never for play.** With `PSXRS_DIAG_DRAW_TRACE`, every draw is numbered as the
//! recorder takes it, and its two programs' hashes and the leading words of their user data are
//! printed. With `PSXRS_DIAG_DRAW_ALONE` too, each draw is submitted and waited for alone, so
//! the last number printed on a device hang is the draw the hang is in: the numbers before it
//! were submitted and finished (`docs/waves/M7.md` §23).

use std::sync::OnceLock;

use super::request::{Bound, DrawRequest, StageRequest};
use crate::constants::draw_trace::{
    BATCH_SYNC_ENV, COPY_TARGETS_ENV, DRAW_ALONE_ENV, DRAW_TRACE_ENV, DRAW_TRACE_STORAGE_WORDS,
    DRAW_TRACE_WORDS, NO_PRESENT_ENV, REFUSE_OWN_DEPTH_ENV,
};

fn asked(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// Whether a draw's line is printed. The variable is read once, not at every draw; a window
/// (`trace_window.rs`) narrows it to some draws of the run.
pub(crate) fn traced() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked(DRAW_TRACE_ENV)) && super::trace_window::open()
}

/// Whether each draw runs in a submission of its own, waited for.
pub(crate) fn alone() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked(DRAW_ALONE_ENV))
}

/// Whether a full batch is waited for instead of sent ahead (`PSXRS_DIAG_BATCH_SYNC`).
pub(crate) fn batch_sync() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked(BATCH_SYNC_ENV))
}

/// The batch limit and the skip lists, each read once (`draw_trace_once.rs`).
#[path = "draw_trace_once.rs"]
pub(crate) mod once;

/// Whether a draw that samples its own read-only depth target is refused
/// (`PSXRS_DIAG_REFUSE_OWN_DEPTH`).
pub(crate) fn refuse_own_depth() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked(REFUSE_OWN_DEPTH_ENV))
}

/// Whether every render target a draw samples is sampled from a copy
/// (`PSXRS_DIAG_COPY_TARGETS`).
pub(crate) fn copy_targets() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked(COPY_TARGETS_ENV))
}

/// Whether frames are filled and counted but never blitted to the window
/// (`PSXRS_DIAG_NO_PRESENT`).
pub(crate) fn no_present() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked(NO_PRESENT_ENV))
}

fn stage(name: &str, stage: &StageRequest) -> String {
    let Some(trace) = &stage.trace else {
        return format!("{name} unknown");
    };
    let words: Vec<String> = trace
        .user
        .iter()
        .take(DRAW_TRACE_WORDS)
        .map(|word| format!("{word:#x}"))
        .collect();
    // The words the program reads at run time (its V#/T#/S# dwords), as the shader sees them.
    let bound: Vec<String> = stage
        .bound
        .iter()
        .filter_map(|(binding, bound)| match bound {
            Bound::Words(bytes) => {
                let words: Vec<String> = bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|word| format!("{:08x}", u32::from_le_bytes(*word)))
                    .collect();
                Some(format!("{binding}: [{}]", words.join(" ")))
            }
            // The head of a copied buffer: the words a loop bound or a count is read from.
            Bound::Storage(bytes) => {
                let words: Vec<String> = bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .take(DRAW_TRACE_STORAGE_WORDS)
                    .map(|word| format!("{:08x}", u32::from_le_bytes(*word)))
                    .collect();
                let lists = super::list_trace::lists(bytes);
                Some(format!(
                    "{binding}: buf {} {lists} [{}]",
                    bytes.len(),
                    words.join(" ")
                ))
            }
            // A render target this stage samples, by address: the dependency a batch shares.
            Bound::Target(address, _) => Some(format!("{binding}: target {address:#x}")),
            Bound::Texture(it) => Some(format!(
                "{binding}: texture {:#x} {:?} nonzero {} of {}",
                it.key.address,
                it.key.format,
                it.bytes.bytes().iter().filter(|byte| **byte != 0).count(),
                it.bytes.bytes().len()
            )),
            _ => None,
        })
        .collect();
    format!(
        "{name} {:016x} [{}] words {}",
        trace.hash,
        words.join(" "),
        bound.join("; ")
    )
}

/// The draw's number as a line, for a recorder or a developer to read beside the others.
pub(super) fn line(number: u64, request: &DrawRequest) -> String {
    let colors: Vec<String> = request
        .colors
        .iter()
        .map(|color| format!("{:#x} {:?}", color.target.address, color.blend))
        .collect();
    let colors = match colors.is_empty() {
        true => "none".to_owned(),
        false => colors.join(","),
    };
    let pixel = request.pixel.as_ref();
    let pixel = pixel.map_or("pixel none".to_owned(), |it| stage("pixel", it));
    format!(
        "draw trace {number}: {}; {pixel}; colors {colors}; {:?} x{}; depth {}",
        stage("vertex", &request.vertex),
        request.topology,
        request.count,
        request.depth.as_ref().map_or_else(
            || "none".to_owned(),
            |depth| format!(
                "{:#x} clear {:?} {:?} {:?} stencil {:?}",
                depth.target.address,
                depth.clear,
                depth.stencil_clear,
                request.depth_test,
                request.stencil.map(|(front, _)| front)
            )
        ),
    )
}

/// What a trace keeps of one stage's program: its hash and the leading user data words. A
/// draw's record chooses its draws by the hash too (`draw_record.rs`), so its folder's
/// variable keeps them as well.
pub(super) fn stage_trace(hash: u64, user: &[u32]) -> Option<super::request::StageTrace> {
    static RECORDED: OnceLock<bool> = OnceLock::new();
    let recorded = || asked(crate::constants::draw_trace::DRAW_RECORD_FOLDER);
    (traced() || *RECORDED.get_or_init(recorded)).then(|| super::request::StageTrace {
        hash,
        user: user.iter().copied().take(DRAW_TRACE_WORDS).collect(),
    })
}

/// Prints the draw's line when it is traced.
pub(crate) fn print(request: &DrawRequest) -> u64 {
    let number = super::trace_window::number();
    if traced() {
        eprintln!("{}", line(number, request));
    }
    number
}
