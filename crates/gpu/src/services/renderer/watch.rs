//! **Diagnostic, opt-in** (`PSXRS_DIAG_WATCH`): the watched guest qword, read after every draw
//! and dispatch so a change names the packet that made it (`docs/waves/M7.md` §20).

use os::GuestAccess;

#[derive(Default)]
pub(super) struct Watch {
    /// The guest program hash of the last dispatch.
    last_dispatch: u64,
    /// The watched qword as it was after the last draw or dispatch.
    last: Option<[u8; 8]>,
}

impl Watch {
    /// Names the program the next change is checked after.
    pub fn dispatch(&mut self, hash: u64) {
        self.last_dispatch = hash;
    }

    /// Reads the watched qword, and says when a draw or dispatch changed it.
    pub fn check(&mut self, memory: &dyn GuestAccess, what: &str) {
        let Some(address) = crate::services::write_watch::watched() else {
            return;
        };
        let mut now = [0u8; 8];
        if memory.read(address, &mut now).is_err() {
            return;
        }
        if let Some(last) = self.last
            && last != now
        {
            let word = |bytes: [u8; 8]| u64::from_le_bytes(bytes);
            eprintln!(
                "diag watch {address:#x}: {:#x} -> {:#x} after {what} (program {:016x})",
                word(last),
                word(now),
                self.last_dispatch
            );
        }
        self.last = Some(now);
    }
}
