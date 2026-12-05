//! libSceNpCommerce's dialog and libSceInvitationDialog: starting and ending each library, its
//! status, and its result while no dialog has run. A commerce dialog's open stops by name (a
//! null parameter is ARG_NULL first, AnyPS5 `Export.cpp:165-166`); the invitation's is not
//! registered; there is nothing to show the dialogs on. So a started library stays at that.
//!
//! - Invitation: the checks of the message dialog, and it holds the dialog service. A result
//!   needs a started library, then a finished dialog, then a pointer (never reached here).
//! - Commerce: it does not use the dialog service. A result needs a pointer, then a finished
//!   dialog. Before a start the references give different codes, so it stops by name.
//!
//! reference-matched: rps5e `np_commerce.rs:68-175`, AnyPS5 and AnyPS5-ps4 `libSceNpCommerce`,
//! PS4Recomp `libSceNpCommerce/ps4_np_commerce.c` (commerce); AnyPS5 `libSceInvitationDialog`
//! and PS4Recomp `libSceInvitationDialog/ps4_invitation_dialog.c` (invitation).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{
    ALREADY_INITIALIZED, ARG_NULL, NOT_FINISHED, NOT_INITIALIZED, STATUS_INITIALIZED, STATUS_NONE,
};
use crate::startup_common_dialog::CommonDialog;
use crate::{Registry, RegistryError, Value};

#[derive(Clone, Copy)]
enum Call {
    Initialize,
    Terminate,
    UpdateStatus,
    GetResult,
    /// The commerce dialog's open: a null parameter is ARG_NULL; a dialog stops by name.
    Open,
}

type Row = (&'static str, &'static str, usize, Call);

const INVITATION: &str = "libSceInvitationDialog";
const INVITATION_CALLS: [Row; 5] = [
    (
        "XvA5KS56wcs",
        "sceInvitationDialogInitialize",
        0,
        Call::Initialize,
    ),
    (
        "B6HVJtDYxEE",
        "sceInvitationDialogTerminate",
        0,
        Call::Terminate,
    ),
    (
        "9+g9iOq+7kg",
        "sceInvitationDialogUpdateStatus",
        0,
        Call::UpdateStatus,
    ),
    (
        "8XKR6wa64iQ",
        "sceInvitationDialogGetResult",
        1,
        Call::GetResult,
    ),
    (
        "WuuUhuKOxwQ",
        "sceInvitationDialogGetResultA",
        1,
        Call::GetResult,
    ),
];

const COMMERCE: &str = "libSceNpCommerce";
const COMMERCE_CALLS: [Row; 5] = [
    ("DfSCDRA3EjY", "sceNpCommerceDialogOpen", 1, Call::Open),
    (
        "0aR2aWmQal4",
        "sceNpCommerceDialogInitialize",
        0,
        Call::Initialize,
    ),
    (
        "m-I92Ab50W8",
        "sceNpCommerceDialogTerminate",
        0,
        Call::Terminate,
    ),
    (
        "LR5cwFMMCVE",
        "sceNpCommerceDialogUpdateStatus",
        0,
        Call::UpdateStatus,
    ),
    (
        "r42bWcQbtZY",
        "sceNpCommerceDialogGetResult",
        1,
        Call::GetResult,
    ),
];

pub(super) fn register(
    registry: &mut Registry,
    service: &Arc<CommonDialog>,
) -> Result<(), RegistryError> {
    let started = Arc::new(AtomicBool::new(false));
    for (nid, name, arity, call) in INVITATION_CALLS {
        let (started, service) = (Arc::clone(&started), Arc::clone(service));
        registry.register_with_arity(
            INVITATION,
            nid,
            name,
            arity,
            Arc::new(move |_| Ok(Value::Integer(invitation(call, &started, &service)))),
        )?;
    }
    let started = Arc::new(AtomicBool::new(false));
    for (nid, name, arity, call) in COMMERCE_CALLS {
        let started = Arc::clone(&started);
        registry.register_with_arity(
            COMMERCE,
            nid,
            name,
            arity,
            Arc::new(move |args| {
                let output = args.integer(0).unwrap_or(0);
                commerce(name, call, &started, output).map(Value::Integer)
            }),
        )?;
    }
    Ok(())
}

fn invitation(call: Call, started: &AtomicBool, service: &CommonDialog) -> u64 {
    match call {
        Call::Initialize => super::status::initialize(started, service),
        Call::Terminate if started.swap(false, Ordering::SeqCst) => {
            service.used.store(false, Ordering::SeqCst);
            0
        }
        Call::UpdateStatus => status(started),
        Call::GetResult if started.load(Ordering::SeqCst) => NOT_FINISHED,
        // No invitation open is registered.
        Call::Terminate | Call::GetResult | Call::Open => NOT_INITIALIZED,
    }
}

fn commerce(
    name: &'static str,
    call: Call,
    started: &AtomicBool,
    output: u64,
) -> Result<u64, RegistryError> {
    Ok(match call {
        Call::Initialize if started.swap(true, Ordering::SeqCst) => ALREADY_INITIALIZED,
        Call::Initialize => 0,
        Call::Terminate if started.swap(false, Ordering::SeqCst) => 0,
        Call::Terminate => NOT_INITIALIZED,
        Call::UpdateStatus => status(started),
        Call::GetResult if !started.load(Ordering::SeqCst) => {
            let reason = "a result before the library is started: the references differ";
            return Err(RegistryError::new("Unimplemented", name, reason));
        }
        Call::GetResult if output == 0 => ARG_NULL,
        Call::GetResult => NOT_FINISHED,
        Call::Open if output == 0 => ARG_NULL,
        Call::Open => {
            let reason = "the front has no surface to show a dialog on";
            return Err(RegistryError::new(name, "dialog", reason));
        }
    })
}

fn status(started: &AtomicBool) -> u64 {
    if started.load(Ordering::SeqCst) {
        STATUS_INITIALIZED
    } else {
        STATUS_NONE
    }
}
