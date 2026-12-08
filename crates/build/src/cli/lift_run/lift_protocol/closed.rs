//! The range where a run maps nothing (`late_modules::closed`). The runner's own mappings are all
//! outside it, and so is every mapping it places itself. A title's mapping goes where it asks,
//! so one there is refused before the runner is asked.

use std::ops::Range;

use os::RegistryError;

use crate::constants::guest;

const PAGE: u64 = 0x1000;

/// Refuses a mapping at an address if any page of it is in `closed`. The host maps whole pages.
pub(crate) fn check(closed: &Range<u64>, address: u64, size: u64) -> Result<(), RegistryError> {
    let start = address & !(PAGE - 1);
    let end = address
        .saturating_add(size)
        .checked_next_multiple_of(PAGE)
        .unwrap_or(u64::MAX);
    if address == 0 || closed.is_empty() || end <= closed.start || start >= closed.end {
        return Ok(());
    }
    let detail = format!(
        "{address:#x}+{size:#x}: the title asks for memory in {:#x}..{:#x}, which is kept \
         unmapped for the data of modules that are not loaded",
        closed.start, closed.end
    );
    Err(RegistryError::new("guest memory", "map", detail))
}

/// Refuses a call that starts a thread whose stack could reach `closed`.
pub(crate) fn check_call(closed: &Range<u64>, call: &os::GuestCall) -> Result<(), RegistryError> {
    match call {
        os::GuestCall::Spawn(thread) => check_stack(closed, thread.stack_size),
        _ => Ok(()),
    }
}

/// Refuses a thread whose stack could reach `closed`. The runner puts each thread's stack at its
/// own place, one stride apart, and does not stop a large one from passing the last of them.
pub(super) fn check_stack(closed: &Range<u64>, size: u64) -> Result<(), RegistryError> {
    let limit = closed.start.saturating_sub(guest::LAST_STACK);
    if closed.is_empty() || size <= limit {
        return Ok(());
    }
    let detail = format!(
        "a thread stack of {size:#x} bytes (at most {limit:#x}) could reach {:#x}, which is kept \
         unmapped for the data of modules that are not loaded",
        closed.start
    );
    Err(RegistryError::new("guest memory", "stack", detail))
}

#[cfg(test)]
mod tests {
    use super::{check, check_stack, guest};

    #[test]
    fn a_stack_that_could_reach_the_closed_range_is_refused() {
        let closed = 0x7_f000_0000..0x8_0000_0000;
        let limit = closed.start - guest::LAST_STACK;
        assert!(check_stack(&closed, 0x4000).is_ok());
        assert!(check_stack(&closed, limit).is_ok());
        let error = check_stack(&closed, limit + 1).expect_err("refused");
        assert!(error.to_string().contains("thread stack"), "{error}");
        assert!(check_stack(&(0..0), u64::MAX).is_ok());
    }

    #[test]
    fn no_page_of_a_mapping_is_in_the_closed_range() {
        let closed = 0x7_f000_0000..0x8_0000_0000;
        let allowed = |address, size| check(&closed, address, size).is_ok();
        assert!(allowed(0, 0x10_0000_0000), "placed by the runner");
        assert!(allowed(0x7_effc_0000, 0x4_0000));
        assert!(allowed(0x8_0000_0000, 0x4000));
        assert!(!allowed(0x7_effc_0000, 0x4_0001), "its last page is inside");
        assert!(!allowed(0x7_ffff_ffff, 1));
        assert!(!allowed(0x1000, u64::MAX), "around all of it");
        assert!(!allowed(0x7_f123_4000, 0x4000));
        let error = check(&closed, 0x7_f000_0000, 0x4000).expect_err("refused");
        assert!(error.to_string().contains("0x7f0000000+0x4000"), "{error}");
        // a title without such data keeps the whole window
        assert!(check(&(0..0), 0x7_f000_0000, 0x4000).is_ok());
    }
}
