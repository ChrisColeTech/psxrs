//! The run's tracking block (docs/12 F2): made before the image starts, named to the image in
//! `PSXRS_LIFT_MEMORY`, and handed to the guest memory's tracker once the image runs. With
//! `PSXRS_LIFT_TRACK=watch` there is none and the write watch answers every look, as it does for
//! an image linked before the block existed. With `PSXRS_LIFT_VIEWS` (docs/12 F3) the image keeps
//! guest memory as shared sections and this process mirrors them (`GuestView`).

use std::sync::atomic::{AtomicU64, Ordering};

use super::write_watch::push::Push;
use crate::constants::guest::WINDOW_SIZE;
use crate::constants::track::{SWITCH_ENV, SWITCH_WATCH};
use os::RegistryError;

/// Past the guest and AMM windows is the runner's own memory.
pub(super) fn inside(kind: &'static str, address: u64, length: usize) -> Result<(), RegistryError> {
    let end = address.checked_add(length as u64);
    let amm = os::mapper::in_amm_window(address, length as u64);
    if amm || end.is_some_and(|end| end <= WINDOW_SIZE) {
        return Ok(());
    }
    Err(refused(kind, address, length, "outside the guest's memory"))
}

pub(super) fn refused(
    kind: &'static str,
    address: u64,
    length: usize,
    reason: &str,
) -> RegistryError {
    let detail = format!("{address:#x}+{length:#x}: {reason}");
    RegistryError::new("guest memory", kind, detail)
}

#[cfg(windows)]
pub(crate) type Tracking = crate::services::platform::TrackBlock;
#[cfg(not(windows))]
pub(crate) struct Tracking;

#[cfg(windows)]
pub(crate) type View = crate::services::platform::GuestView;
#[cfg(not(windows))]
pub(crate) struct View;

#[cfg(not(windows))]
impl View {
    pub(crate) fn active(&self) -> bool {
        false
    }
    pub(crate) fn read(&self, _address: u64, _bytes: &mut [u8]) -> Result<(), String> {
        Err(UNSUPPORTED.to_owned())
    }
    pub(crate) fn write(&self, _address: u64, _bytes: &[u8]) -> Result<(), String> {
        Err(UNSUPPORTED.to_owned())
    }
}

#[cfg(not(windows))]
impl os::sections::GuestSections for View {
    fn generation(&self) -> u64 {
        0
    }
    fn live(&self) -> Vec<os::sections::GuestSection> {
        Vec::new()
    }
    fn open(&self, _section: &os::sections::GuestSection) -> Result<u64, String> {
        Err(UNSUPPORTED.to_owned())
    }
}

#[cfg(not(windows))]
const UNSUPPORTED: &str = "page-protection tracking is implemented for Windows only";

/// Whether the guest's protection allows `access` (`Protections::READ` or `WRITE`) at both ends
/// of `[address, address + length)`. The mirror reads and writes through any protection, as
/// `ReadProcessMemory`/`NtWriteVirtualMemory` do not; this keeps their refusals. Ranges no call
/// mapped or protected (modules, stacks) are allowed.
pub(super) fn allowed(
    protections: &os::Protections,
    (address, length): (u64, usize),
    access: u32,
) -> Result<(), String> {
    let last = address + (length as u64).saturating_sub(1);
    for at in [address, last] {
        let asked = protections
            .reported(at)
            .map_err(|error| error.to_string())?;
        if asked.is_some_and(|asked| os::Protections::access(asked) & access == 0) {
            return Err(format!(
                "the guest's protection at {at:#x} does not allow it"
            ));
        }
    }
    Ok(())
}

/// Blocks made by this process, so that two runs never share a name.
static MADE: AtomicU64 = AtomicU64::new(0);

/// A new block, unless the run keeps the write watch, with the name the image is given.
pub(crate) fn tracking() -> Result<Option<Tracking>, String> {
    let switch = std::env::var(SWITCH_ENV).ok();
    if switch.as_deref() == Some(SWITCH_WATCH) || (!cfg!(windows) && switch.is_none()) {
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

/// The tracker's backend for `block`, and the mirror unless the run keeps private memory.
#[cfg(windows)]
pub(super) fn attach(
    mut block: Tracking,
    child: &std::process::Child,
) -> Result<(Push, Option<View>), String> {
    use crate::constants::track::{VIEWS_ENV, VIEWS_OFF};
    block.attach(child)?;
    let block = std::sync::Arc::new(block);
    let view = match std::env::var(VIEWS_ENV).ok().as_deref() {
        Some(VIEWS_OFF) => None,
        _ => Some(View::open(std::sync::Arc::clone(&block), child)?),
    };
    Ok((Push::new(Box::new(block)), view))
}

/// Says once per process that guest memory is read through the mirror, so a run's log shows
/// which memory model it had.
pub(super) fn announce() {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| eprintln!("lift memory: guest memory is shared (mirrored sections)"));
}

#[cfg(not(windows))]
fn make(_name: &str) -> Result<Tracking, String> {
    Err(format!("{SWITCH_ENV}: {UNSUPPORTED}"))
}

#[cfg(not(windows))]
fn named(_track: &Tracking) -> &str {
    ""
}

#[cfg(not(windows))]
pub(super) fn attach(
    _block: Tracking,
    _child: &std::process::Child,
) -> Result<(Push, Option<View>), String> {
    Err(format!("{SWITCH_ENV}: {UNSUPPORTED}"))
}
