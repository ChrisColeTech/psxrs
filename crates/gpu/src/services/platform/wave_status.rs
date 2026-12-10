//! The status words a wave-model module reports in (`shader::wave_layout`): a flag it set is
//! refused by name, with the guest address of the access that set it; and the log of the
//! guest pages its stores and atomics wrote.

use shader::wave_layout::{
    FLAG_DESCRIPTOR, FLAG_FORMAT, FLAG_SWIZZLED, FLAG_UNMAPPED, LOG_PAGES, PAGE_SHIFT,
    STATUS_ADDRESS, STATUS_FLAGS, STATUS_LOG, STATUS_LOGGED,
};

use crate::model::Error;

const NAMED: [(u32, &str); 4] = [
    (
        FLAG_UNMAPPED,
        "read or wrote guest memory no committed run holds",
    ),
    (
        FLAG_SWIZZLED,
        "used a swizzled buffer V#, which the wave model doesn't address",
    ),
    (
        FLAG_FORMAT,
        "used a packed buffer format the wave model doesn't convert",
    ),
    (
        FLAG_DESCRIPTOR,
        "read an image through a T# or S# that isn't the one the dispatch bound (the address \
         is the T#'s first two words)",
    ),
];

fn word(bytes: &[u8], at: u32) -> u32 {
    let at = at as usize * 4;
    let found = bytes.get(at..at + 4).and_then(|it| it.try_into().ok());
    found.map(u32::from_le_bytes).unwrap_or_default()
}

/// The guest ranges (a 16 KiB page each) the dispatches logged writing; `None` when the log
/// overflowed, so any page may have been written.
pub(super) fn written_pages(bytes: &[u8]) -> Option<Vec<(u64, u64)>> {
    let logged = word(bytes, STATUS_LOGGED);
    (logged <= LOG_PAGES).then(|| {
        let page = |at| u64::from(word(bytes, STATUS_LOG + at)) << PAGE_SHIFT;
        (0..logged).map(|at| (page(at), 1 << PAGE_SHIFT)).collect()
    })
}

/// Refuses the flags the status words hold, by name.
pub(super) fn status_flags(bytes: &[u8]) -> Result<(), Error> {
    let word = |at: u32| word(bytes, at);
    let flags = word(STATUS_FLAGS);
    if flags == 0 {
        return Ok(());
    }
    let address = u64::from(word(STATUS_ADDRESS)) | u64::from(word(STATUS_ADDRESS + 1)) << 32;
    let reasons: Vec<&str> = (NAMED.iter())
        .filter(|(flag, _)| flags & flag != 0)
        .map(|(_, reason)| *reason)
        .collect();
    Err(Error::Unsupported(format!(
        "the wave model's dispatch {} (last at guest address {address:#x})",
        reasons.join(", and ")
    )))
}
