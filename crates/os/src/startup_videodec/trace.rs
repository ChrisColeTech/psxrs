//! An opt-in line per `sceVideodecDecode`/`Flush` call (`PSXRS_DIAG_VIDEODEC=1`), for timing a
//! movie against the frame log (`frames.csv`, unix ms): the call's start in unix microseconds,
//! the access unit's size, pts and attached value, the call's cost, and the picture handed
//! back (its pts and attached value), or none.

use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::videodec::Picture;

const ENV: &str = "PSXRS_DIAG_VIDEODEC";

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os(ENV).is_some())
}

/// The call's start, when the trace is on.
pub(super) fn start() -> Option<(Instant, SystemTime)> {
    enabled().then(|| (Instant::now(), SystemTime::now()))
}

/// The access unit as the title gave it: size, pts, attached value.
pub(super) type Unit = (u64, u64, u64);

/// One call's line: a decode with its unit, a flush without one.
pub(super) fn line(
    began: Option<(Instant, SystemTime)>,
    handle: u32,
    unit: Option<Unit>,
    picture: Option<&Picture>,
) {
    let Some((began, wall)) = began else {
        return;
    };
    let unix = wall
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_micros());
    let cost = began.elapsed().as_micros();
    let call = if unit.is_some() { "decode" } else { "flush" };
    let out = picture.map_or("none".to_string(), |picture| {
        format!("pts {} attached {:#x}", picture.pts, picture.attached)
    });
    let (size, pts, attached) = unit.unwrap_or_default();
    eprintln!(
        "videodec {call}: unix_us {unix} handle {handle} au_bytes {size} in_pts {pts} \
         in_attached {attached:#x} cost_us {cost} out {out}"
    );
}
