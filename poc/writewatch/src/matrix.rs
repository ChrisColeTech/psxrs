//! One race from the command line, or the whole matrix: the exact protocol under every kind of
//! store and timing, then the two broken versions, which must miss.

use crate::host::Settings;
use crate::kinds::{self, KINDS, NAMES, RANDOM};
use crate::probe::GUEST_WINDOW;
use crate::race::{self, Race, Variant};
use crate::sys::PAGE;

pub fn one(arguments: &[String]) -> Result<(), String> {
    let number = |at: usize| -> Result<u64, String> {
        let text = arguments.get(at).ok_or(format!("argument {at} missing"))?;
        if text == "random" {
            return Ok(u64::from(RANDOM));
        }
        text.parse().map_err(|_| format!("argument {at}: {text}"))
    };
    let variant = match arguments.get(8).map(String::as_str) {
        Some("read-first") => Variant::ReadFirst,
        Some("drop-report") => Variant::DropReport,
        Some("unlocked") => Variant::Unlocked,
        _ => Variant::Exact,
    };
    let seconds = arguments
        .first()
        .and_then(|text| text.parse().ok())
        .unwrap_or(10.0);
    let config = [
        number(1)?,
        number(2)?,
        number(3)?,
        number(4)?,
        number(5)?,
        number(6)?,
        number(7)?,
    ];
    let failed = !show(&build(seconds, config, variant))?;
    if failed {
        Err("unexpected result".to_owned())
    } else {
        Ok(())
    }
}

/// `[pages, writers, kind, jitter, resetters, host writers, trim every]`.
fn build(seconds: f64, c: [u64; 7], variant: Variant) -> Race {
    Race {
        settings: Settings {
            reserve: GUEST_WINDOW,
            area: c[0] * PAGE as u64,
            writers: c[1] as u32,
            kind: c[2] as u32,
            jitter: c[3] as u32,
        },
        seconds,
        resetters: c[4] as usize,
        host_writers: c[5] as usize,
        trim_every: c[6],
        variant,
    }
}

/// Runs one race and prints its line; true when the result is the expected one (no miss for
/// the exact protocol, at least one for a broken one).
fn show(race: &Race) -> Result<bool, String> {
    let s = &race.settings;
    let kind = if s.kind == RANDOM {
        "random"
    } else {
        NAMES[s.kind as usize]
    };
    let outcome = race::run(race)?;
    // `Unlocked` is not broken: it parks its resetters before the check, so it must not miss
    // either. It shows whether the kernel loses a flag when resets run at once.
    let expected = if matches!(race.variant, Variant::Exact | Variant::Unlocked) {
        outcome.misses == 0
    } else {
        outcome.misses > 0
    };
    let expected = expected && outcome.errors == 0;
    println!(
        "{} {:?} pages={} writers={} kind={kind} jitter={} resetters={} host-writers={} trim={} | \
         rounds={} guest-stores={} host-writes={} reports={} trims={} changed={} flagged={} \
         window={} misses={} errors={}",
        if expected { "ok  " } else { "BAD " },
        race.variant,
        s.area / PAGE as u64,
        s.writers,
        s.jitter,
        race.resetters,
        race.host_writers,
        race.trim_every,
        outcome.rounds,
        outcome.stores,
        outcome.host_writes,
        outcome.reports,
        outcome.trims,
        outcome.changed,
        outcome.flagged,
        outcome.window,
        outcome.misses,
        outcome.errors,
    );
    Ok(expected)
}

pub fn all(seconds: f64) -> Result<(), String> {
    let random = u64::from(kinds::RANDOM);
    let exact: Vec<[u64; 7]> = vec![
        [1, 8, random, 0, 0, 0, 0],
        [1, 32, random, 50, 2, 2, 0],
        [2, 16, 4, 0, 1, 0, 0],
        [16, 8, random, 200, 2, 2, 50],
        [256, 16, random, 1000, 3, 2, 20],
        [1024, 8, random, 5000, 2, 1, 0],
        [4096, 48, random, 20000, 4, 4, 100],
        [16, 0, random, 0, 0, 8, 0],
        [256, 0, random, 0, 2, 12, 0],
    ];
    let mut bad = 0;
    for config in exact {
        bad += usize::from(!show(&build(seconds, config, Variant::Exact))?);
    }
    for kind in 0..u64::from(KINDS) {
        bad += usize::from(!show(&build(
            seconds / 2.0,
            [4, 8, kind, 100, 1, 0, 0],
            Variant::Exact,
        ))?);
    }
    let broken = [256, 8, random, 5000, 0, 0, 0];
    bad += usize::from(!show(&build(seconds, broken, Variant::ReadFirst))?);
    bad += usize::from(!show(&build(
        seconds,
        [256, 8, random, 20000, 0, 0, 0],
        Variant::DropReport,
    ))?);
    let unlocked = [16, 8, random, 200, 4, 2, 50];
    bad += usize::from(!show(&build(seconds * 1.5, unlocked, Variant::Unlocked))?);
    println!(
        "matrix: {}",
        if bad == 0 {
            "every line as expected".to_owned()
        } else {
            format!("{bad} BAD")
        }
    );
    if bad == 0 {
        Ok(())
    } else {
        Err(format!("{bad} lines not as expected"))
    }
}
