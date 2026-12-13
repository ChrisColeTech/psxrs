//! Dialog library lifecycle. Only an attached save consumer can display a choice;
//! without one a well-formed Open still stops by name.
//! The common service states, status numbers and error codes are reference-matched.

mod online;
mod save_dialog;
mod save_dialog_session;
mod status;
mod system;
pub(crate) use save_dialog_session::SaveSession;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::startup_common_dialog::CommonDialog;
use crate::{Registry, RegistryError, Value};

const NOT_SYSTEM_INITIALIZED: u64 = 0x80b8_0001;
const NOT_INITIALIZED: u64 = 0x80b8_0003;
const ALREADY_INITIALIZED: u64 = 0x80b8_0004;
const NOT_FINISHED: u64 = 0x80b8_0005;
const INVALID_STATE: u64 = 0x80b8_0006;
const BUSY: u64 = 0x80b8_0008;
const NOT_RUNNING: u64 = 0x80b8_000b;
const ARG_NULL: u64 = 0x80b8_000d;
const STATUS_NONE: u64 = 0;
const STATUS_INITIALIZED: u64 = 1;
const READY: u64 = 1;

#[derive(Clone, Copy)]
enum Call {
    Initialize,
    Terminate,
    Open,
    UpdateStatus,
    /// A call that needs a running dialog: close, a progress bar's value.
    OnRunning,
    GetResult,
    IsReadyToDisplay,
}

const MSG: &str = "libSceMsgDialog";
const MSG_NATIVE: &str = "libSceMsgDialog.native";
const SAVE: &str = "libSceSaveDataDialog";
const CALLS: [(&str, &str, &str, usize, Call); 15] = [
    (
        MSG,
        "lDqxaY1UbEo",
        "sceMsgDialogInitialize",
        0,
        Call::Initialize,
    ),
    (
        MSG,
        "ePw-kqZmelo",
        "sceMsgDialogTerminate",
        0,
        Call::Terminate,
    ),
    (MSG, "b06Hh0DPEaE", "sceMsgDialogOpen", 1, Call::Open),
    (
        MSG,
        "6fIC3XKt2k0",
        "sceMsgDialogUpdateStatus",
        0,
        Call::UpdateStatus,
    ),
    (MSG, "HTrcDKlFKuM", "sceMsgDialogClose", 0, Call::OnRunning),
    (
        MSG,
        "wTpfglkmv34",
        "sceMsgDialogProgressBarSetValue",
        2,
        Call::OnRunning,
    ),
    (
        MSG,
        "Lr8ovHH9l6A",
        "sceMsgDialogGetResult",
        1,
        Call::GetResult,
    ),
    (
        SAVE,
        "s9e3+YpRnzw",
        "sceSaveDataDialogInitialize",
        0,
        Call::Initialize,
    ),
    (
        SAVE,
        "YuH2FA7azqQ",
        "sceSaveDataDialogTerminate",
        0,
        Call::Terminate,
    ),
    (SAVE, "4tPhsP6FpDI", "sceSaveDataDialogOpen", 1, Call::Open),
    (
        SAVE,
        "KK3Bdg1RWK0",
        "sceSaveDataDialogUpdateStatus",
        0,
        Call::UpdateStatus,
    ),
    (
        SAVE,
        "fH46Lag88XY",
        "sceSaveDataDialogClose",
        1,
        Call::OnRunning,
    ),
    (
        SAVE,
        "hay1CfTmLyA",
        "sceSaveDataDialogProgressBarSetValue",
        2,
        Call::OnRunning,
    ),
    (
        SAVE,
        "yEiJ-qqr6Cg",
        "sceSaveDataDialogGetResult",
        1,
        Call::GetResult,
    ),
    (
        SAVE,
        "en7gNVnh878",
        "sceSaveDataDialogIsReadyToDisplay",
        0,
        Call::IsReadyToDisplay,
    ),
];

pub(crate) fn register(
    registry: &mut Registry,
    service: Arc<CommonDialog>,
) -> Result<(), RegistryError> {
    online::register(registry, &service)?;
    system::register(registry)?;
    let probe = Arc::new(save_dialog::Probe::new());
    // Each library owns the common service from initialization to termination.
    let started = [MSG, SAVE].map(|library| (library, Arc::new(AtomicBool::new(false))));
    for (library, nid, name, arity, call) in CALLS.into_iter().chain(status::CALLS) {
        let Some((_, started)) = started.iter().find(|(owner, _)| *owner == library) else {
            continue;
        };
        // A PS5 title links the message dialog as `libSceMsgDialog.native` (same NIDs).
        let names: &[&str] = if library == MSG {
            &[MSG, MSG_NATIVE]
        } else {
            &[library]
        };
        for &library in names {
            let (started, service) = (Arc::clone(started), Arc::clone(&service));
            let probe = Arc::clone(&probe);
            registry.register_with_arity(
                library,
                nid,
                name,
                arity,
                Arc::new(move |args| {
                    if library == SAVE
                        && let Some(session) = service.saves.get()
                    {
                        return session.call(call, name, args, &started, &service, &probe);
                    }
                    let parameter = args.integer(0).unwrap_or(0);
                    let code = match call {
                        Call::Initialize => status::initialize(&started, &service),
                        Call::Terminate if started.swap(false, Ordering::SeqCst) => {
                            service.used.store(false, Ordering::SeqCst);
                            0
                        }
                        Call::Terminate => NOT_INITIALIZED,
                        Call::Open if !started.load(Ordering::SeqCst) => INVALID_STATE,
                        Call::Open if parameter == 0 => ARG_NULL,
                        Call::Open => {
                            if library == SAVE {
                                probe.observe(args, parameter);
                            }
                            let reason = "the front has no surface to show a dialog on";
                            return Err(RegistryError::new(name, "dialog", reason));
                        }
                        Call::UpdateStatus if started.load(Ordering::SeqCst) => STATUS_INITIALIZED,
                        Call::UpdateStatus => STATUS_NONE,
                        Call::OnRunning => NOT_RUNNING,
                        Call::GetResult => NOT_FINISHED,
                        Call::IsReadyToDisplay => READY,
                    };
                    Ok(Value::Integer(code))
                }),
            )?;
        }
    }
    Ok(())
}
