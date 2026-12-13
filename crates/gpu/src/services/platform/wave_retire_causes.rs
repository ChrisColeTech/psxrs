//! **Diagnostic, never for play.** With `PSXRS_DIAG_RETIRES=1`, each retirement of the wave
//! stream's runs (`wave_stream_retire.rs`) is timed by cause in short per-thread buckets.
//! A caller names its cause with `because`
//! just before it retires; a retirement with none named counts as `settle`. A host access that
//! waits names what in the runs reached it with `detail` (`wave_flight.rs`, FLWIN-REF R2), and
//! names its cause only when its caller named none (`because_unless_named`).

use std::cell::Cell;
use std::sync::OnceLock;
use std::time::Instant;

#[path = "wave_retire_buckets.rs"]
mod buckets;
pub(super) use buckets::{Scope, measure};

const SETTLE: &str = "settle";

thread_local! {
    static CAUSE: Cell<&'static str> = const { Cell::new(SETTLE) };
    static DETAIL: Cell<Option<&'static str>> = const { Cell::new(None) };
    static PACKET: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// Names the packet this thread is running by its opcode (`None` once it is done): a
/// retirement made while it runs is counted under it too (FLWIN-REF R12). The name is looked
/// up only when retirements are counted, and from a table made once: the opcode table's text,
/// read at every packet, was 14.7 ms of the command thread's pier frame (`docs/waves/BIND-FL.md`)
/// and made the counted walk unlike the uncounted one (`docs/waves/WAIT-FL.md`).
pub(crate) fn because_packet(opcode: Option<u8>) {
    if wanted() {
        super::release::packet(opcode);
        if opcode.is_none() {
            clear();
        }
        PACKET.with(|it| it.set(opcode.map(packet_name)));
    }
}

/// The packet's name, from a table of every opcode's made on first use.
pub(super) fn packet_name(opcode: u8) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let name = |opcode| crate::formats::pm4::opcode_name(opcode).unwrap_or("a packet");
        (0..=u8::MAX).map(name).collect()
    });
    names[usize::from(opcode)]
}

pub(super) fn wanted() -> bool {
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

fn clear() {
    CAUSE.with(|it| it.set(SETTLE));
    DETAIL.with(|it| it.set(None));
}

pub(super) fn idle() {
    if wanted() {
        clear();
    }
}

type Names = (&'static str, &'static str, &'static str);

fn take() -> Names {
    let packet = PACKET.with(Cell::get).unwrap_or("-");
    let cause = CAUSE.with(|it| it.replace(SETTLE));
    let detail = DETAIL.with(|it| it.replace(None)).unwrap_or("-");
    (packet, cause, detail)
}

/// The normal path specializes to no extra clocks or counters inside the wait loop.
pub(super) trait Observe {
    fn clear_writes(&mut self, writes: &mut super::wave_stream::Writes) {
        *writes = super::wave_stream::Writes::default();
    }
    fn waited(&mut self, _: Instant) {}
    fn cleanup(&mut self) {}
    fn notify(&mut self, work: impl FnOnce()) {
        work();
    }
}

impl Observe for () {}

#[cfg(test)]
mod tests {
    use super::{CAUSE, DETAIL, PACKET, packet_name, take};
    use crate::constants::opcodes::{DISPATCH_DIRECT, NOP};

    #[test]
    fn a_packet_is_named_from_the_table_as_the_opcode_list_names_it() {
        for opcode in [DISPATCH_DIRECT, NOP, 0xff] {
            let listed = crate::formats::pm4::opcode_name(opcode).unwrap_or("a packet");
            assert_eq!(packet_name(opcode), listed);
        }
        assert_eq!(packet_name(DISPATCH_DIRECT), "DispatchDirect");
    }

    #[test]
    fn a_cause_and_detail_apply_once_but_the_packet_survives() {
        PACKET.with(|it| it.set(Some("Draw")));
        CAUSE.with(|it| it.set("label landing"));
        DETAIL.with(|it| it.set(Some("a run reads it")));
        assert_eq!(take(), ("Draw", "label landing", "a run reads it"));
        assert_eq!(take(), ("Draw", "settle", "-"));
        PACKET.with(|it| it.set(None));
    }
}
