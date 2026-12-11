//! **Diagnostic, never for play.** With `PSXRS_DIAG_STREAM_REACH`, a vertex stream that a draw
//! fetches past its V#'s records is printed: the program, the draw's least and greatest record,
//! and the V# (`docs/waves/M7.md` §26). Each distinct line is printed once.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use super::vertex_range::Copied;
use crate::constants::draw_trace::STREAM_REACH_ENV;
use crate::model::descriptors::BufferView;

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os(STREAM_REACH_ENV).is_some())
}

/// The program hash the variable names, read once: this is asked at every stream of every
/// draw, and the environment's lock and scan cost more than the rest of a stream's set-up.
fn asked() -> Option<u64> {
    static ASKED: OnceLock<Option<u64>> = OnceLock::new();
    *ASKED.get_or_init(|| named(std::env::var(STREAM_REACH_ENV).ok().as_deref()))
}

/// The hash a setting names, with or without `0x`.
fn named(setting: Option<&str>) -> Option<u64> {
    u64::from_str_radix(setting?.trim_start_matches("0x"), 16).ok()
}

/// When the variable names this program's hash, prints its stream: the input's location, the
/// V#'s formats and stride, the attribute's offset and the leading bytes, once per line.
pub(super) fn described(
    hash: u64,
    (location, offset, word3): (u32, u32, u32),
    view: &BufferView,
    bytes: &[u8],
) {
    if asked() != Some(hash) {
        return;
    }
    let lead: Vec<String> = bytes
        .iter()
        .take(32)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let line = format!(
        "psxrs: stream of {hash:016x}: location {location} offset {offset} V# format {}/{} \
         stride {} records {} word3 {word3:#x}; bytes {}",
        view.data_format,
        view.number_format,
        view.stride,
        view.records,
        lead.join("")
    );
    print_once(line);
}

fn print_once(line: String) {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut seen) = seen.lock()
        && seen.len() < 64
        && seen.insert(line.clone())
    {
        eprintln!("{line}");
    }
}

/// Prints the stream when it is read outside its records and the line is new.
pub(super) fn outside(hash: u64, ends: Option<(i64, i64)>, view: &BufferView, copied: &Copied) {
    if !on() || !copied.outside {
        return;
    }
    let line = format!(
        "psxrs: stream reach: vertex {hash:016x} records {ends:?} past V# {:#x} records {} \
         stride {} format {}/{}; copied {} bytes from {}",
        view.address,
        view.records,
        view.stride,
        view.data_format,
        view.number_format,
        copied.length,
        copied.start
    );
    print_once(line);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_setting_names_a_hash_with_or_without_the_prefix_and_no_setting_names_none() {
        let hash = Some(0x23da_6890_80e2_4b9c);
        assert_eq!(super::named(Some("0x23da689080e24b9c")), hash);
        assert_eq!(super::named(Some("23da689080e24b9c")), hash);
        assert_eq!(super::named(Some("")), None);
        assert_eq!(super::named(None), None);
    }
}
