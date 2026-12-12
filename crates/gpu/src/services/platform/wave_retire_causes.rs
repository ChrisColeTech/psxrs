//! **Diagnostic, never for play.** With `PSXRS_DIAG_RETIRES=1`, each retirement of the wave
//! stream's runs (`wave_stream_retire.rs`) is counted by its cause, and the counts are printed
//! every 500 retirements (docs/waves/L1-GFX7.md §7). A caller names its cause with `because`
//! just before it retires; a retirement with none named counts as `settle`. A host access that
//! waits names what in the runs reached it with `detail` (`wave_flight.rs`, FLWIN-REF R2), and
//! names its cause only when its caller named none (`because_unless_named`).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

const SETTLE: &str = "settle";
const EVERY: u64 = 500;

thread_local! {
    static CAUSE: Cell<&'static str> = const { Cell::new(SETTLE) };
    static DETAIL: Cell<Option<&'static str>> = const { Cell::new(None) };
    static PACKET: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// Names the packet this thread is running by its opcode (`None` once it is done): a
/// retirement made while it runs is counted under it too (FLWIN-REF R12). The name is looked
/// up only when retirements are counted: the lookup reads the opcode table's text, which at
/// every packet was 14.7 ms of the command thread's pier frame (`docs/waves/BIND-FL.md`).
pub(crate) fn because_packet(opcode: Option<u8>) {
    if wanted() {
        let name = |opcode| crate::formats::pm4::opcode_name(opcode).unwrap_or("a packet");
        PACKET.with(|it| it.set(opcode.map(name)));
    }
}

fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_RETIRES").is_ok_and(|it| it == "1"))
}

/// Names the cause of the retirement this thread makes next.
pub(crate) fn because(cause: &'static str) {
    if wanted() {
        CAUSE.with(|it| it.set(cause));
    }
}

/// Names the cause unless the caller already named one.
pub(super) fn because_unless_named(cause: &'static str) {
    if wanted() && CAUSE.with(Cell::get) == SETTLE {
        CAUSE.with(|it| it.set(cause));
    }
}

/// Names what made the retirement this thread makes next necessary.
pub(super) fn detail(what: &'static str) {
    if wanted() {
        DETAIL.with(|it| it.set(Some(what)));
    }
}

/// The key a retirement is counted under: its cause, and what made it necessary.
fn key(cause: &'static str, detail: Option<&'static str>) -> String {
    match detail {
        Some(detail) => format!("{cause}: {detail}"),
        None => cause.to_owned(),
    }
}

/// Counts a retirement (`retired` says whether any run was waited for) under the cause named.
pub(super) fn count(retired: bool) {
    if !wanted() {
        return;
    }
    let cause = CAUSE.with(|it| it.replace(SETTLE));
    let detail = DETAIL.with(|it| it.replace(None));
    if !retired {
        return;
    }
    let mut key = key(cause, detail);
    if let Some(packet) = PACKET.with(Cell::get) {
        key = format!("{packet}: {key}");
    }
    static COUNTS: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
    let mut counts = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    *counts.entry(key).or_default() += 1;
    if counts.values().sum::<u64>().is_multiple_of(EVERY) {
        eprintln!("diag retires by cause: {counts:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::key;

    #[test]
    fn a_retirement_is_counted_by_its_cause_and_what_reached_it() {
        assert_eq!(key("settle", None), "settle");
        assert_eq!(
            key("label landing", Some("a run reads it")),
            "label landing: a run reads it"
        );
    }
}
