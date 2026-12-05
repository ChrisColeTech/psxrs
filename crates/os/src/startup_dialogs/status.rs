//! `sceMsgDialogGetStatus` and `sceSaveDataDialogGetStatus`: the status that the two
//! `UpdateStatus` calls answer too, since no dialog ever runs here to change it.
//! reference-matched: shadPS4Plus `system/msgdialog.cpp:46-49,147-150` and
//! `save_data/dialog/savedatadialog.cpp:46-49,137-140`, PS4Recomp `libSceMsgDialog/
//! ps4_msg_dialog.c:219-228` (the message dialog's), AnyPS5-ps4 `libSceMsgDialog/
//! Export.cpp:134-139` and `libSceSaveDataDialog.native/Export.cpp:27-33`.

use std::sync::atomic::{AtomicBool, Ordering};

use super::{ALREADY_INITIALIZED, BUSY, Call, MSG, NOT_SYSTEM_INITIALIZED, SAVE};
use crate::startup_common_dialog::CommonDialog;

/// A library's start: the system's dialog service initialized, the library not started, and
/// the service free.
pub(super) fn initialize(started: &AtomicBool, service: &CommonDialog) -> u64 {
    if !service.initialized.load(Ordering::SeqCst) {
        return NOT_SYSTEM_INITIALIZED;
    }
    if started.load(Ordering::SeqCst) {
        return ALREADY_INITIALIZED;
    }
    if service.used.swap(true, Ordering::SeqCst) {
        return BUSY;
    }
    started.store(true, Ordering::SeqCst);
    0
}

pub(super) const CALLS: [(&str, &str, &str, usize, Call); 2] = [
    (
        MSG,
        "CWVW78Qc3fI",
        "sceMsgDialogGetStatus",
        0,
        Call::UpdateStatus,
    ),
    (
        SAVE,
        "ERKzksauAJA",
        "sceSaveDataDialogGetStatus",
        0,
        Call::UpdateStatus,
    ),
];
