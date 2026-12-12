//! Which draws a run records (`draw_record.rs`): the folder, the pixel program, and its
//! draws in groups (`constants/draw_record.rs`).

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::super::request::DrawRequest;
use crate::constants::draw_record::{DRAW_RECORD_EVERY, DRAW_RECORD_FOLDER, DRAW_RECORD_PIXEL};

/// What is recorded: the folder, the pixel program, and which of its draws.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct Chosen {
    pub folder: PathBuf,
    pub pixel: u64,
    /// How long after one group of records the next begins; `None` records one group.
    every: Option<Duration>,
    /// The draws in a group: consecutive draws of the program.
    draws: u32,
}

/// The three variables' values as what they ask for; `None` without a folder and a hash.
fn setting(folder: Option<String>, pixel: Option<String>, every: Option<String>) -> Option<Chosen> {
    let pixel = u64::from_str_radix(pixel?.trim(), 16).ok()?;
    let (every, draws) = match every {
        Some(every) => {
            let (every, draws) = every.split_once(':')?;
            let every = Duration::try_from_secs_f64(every.parse().ok()?).ok()?;
            ((!every.is_zero()).then_some(every), draws.parse().ok()?)
        }
        None => (None, 1),
    };
    Some(Chosen {
        folder: PathBuf::from(folder?),
        pixel,
        every,
        draws,
    })
}

pub(super) fn chosen() -> Option<&'static Chosen> {
    static CHOSEN: OnceLock<Option<Chosen>> = OnceLock::new();
    let read = |name: &str| std::env::var(name).ok();
    let made = || {
        setting(
            read(DRAW_RECORD_FOLDER),
            read(DRAW_RECORD_PIXEL),
            read(DRAW_RECORD_EVERY),
        )
    };
    CHOSEN.get_or_init(made).as_ref()
}

/// When the last group of records began, and how many of its draws are taken.
type Taken = (Option<Instant>, u32);

/// The number of the record a draw of the chosen program at `now` is, if it is one.
fn turn(taken: &mut Taken, chosen: &Chosen, now: Instant) -> Option<u32> {
    let due = match (taken.0, chosen.every) {
        (None, _) => true,
        (Some(began), Some(every)) => taken.1 >= chosen.draws && now - began >= every,
        (Some(_), None) => false,
    };
    if due {
        *taken = (Some(now), 0);
    }
    (taken.1 < chosen.draws).then(|| {
        taken.1 += 1;
        taken.1 - 1
    })
}

/// The record's number when this draw is one to record: `n` for `<hash>-<n>.drec`. The
/// request holds its programs' hashes while the folder's variable is set (`draw_trace.rs`).
pub(in super::super) fn wanted(request: &DrawRequest) -> Option<u32> {
    let chosen = chosen()?;
    let hash = request.pixel.as_ref()?.trace.as_ref()?.hash;
    if hash != chosen.pixel {
        return None;
    }
    static TAKEN: Mutex<Taken> = Mutex::new((None, 0));
    turn(&mut *TAKEN.lock().ok()?, chosen, Instant::now())
}

#[cfg(test)]
#[path = "tests/draw_record.rs"]
mod tests;
