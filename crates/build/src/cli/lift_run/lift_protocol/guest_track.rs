//! The run's tracking block (docs/12 F2): made before the image starts when
//! `PSXRS_LIFT_TRACK=push`, named to the image in `PSXRS_LIFT_MEMORY`, and handed to the guest
//! memory's tracker once the image runs. Without the switch there is none and the write watch
//! answers every look.

use std::sync::atomic::{AtomicU64, Ordering};

use super::write_watch::push::Push;
use crate::constants::track::{SWITCH_ENV, SWITCH_PUSH};

#[cfg(windows)]
pub(crate) type Tracking = crate::services::platform::TrackBlock;
#[cfg(not(windows))]
pub(crate) struct Tracking;

/// Blocks made by this process, so that two runs never share a name.
static MADE: AtomicU64 = AtomicU64::new(0);

/// A new block when the run tracks by page protection, with the name the image is given.
pub(crate) fn tracking() -> Result<Option<Tracking>, String> {
    if std::env::var(SWITCH_ENV).ok().as_deref() != Some(SWITCH_PUSH) {
        return Ok(None);
    }
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    let name = format!("Local\\psxrs-track-{}-{made}", std::process::id());
    make(&name).map(Some)
}

/// The name to give the image, or "" for none.
pub(crate) fn name(track: Option<&Tracking>) -> String {
    track.map_or_else(String::new, |track| named(track).to_owned())
}

#[cfg(windows)]
fn make(name: &str) -> Result<Tracking, String> {
    Tracking::create(name)
}

#[cfg(windows)]
fn named(track: &Tracking) -> &str {
    track.name()
}

#[cfg(windows)]
pub(super) fn attach(mut block: Tracking, child: &std::process::Child) -> Result<Push, String> {
    block.attach(child)?;
    Ok(Push::new(Box::new(block)))
}

#[cfg(not(windows))]
fn make(_name: &str) -> Result<Tracking, String> {
    Err(format!(
        "{SWITCH_ENV}={SWITCH_PUSH} is implemented for Windows only"
    ))
}

#[cfg(not(windows))]
fn named(_track: &Tracking) -> &str {
    ""
}

#[cfg(not(windows))]
pub(super) fn attach(_block: Tracking, _child: &std::process::Child) -> Result<Push, String> {
    Err(format!(
        "{SWITCH_ENV}={SWITCH_PUSH} is implemented for Windows only"
    ))
}
