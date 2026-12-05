//! libSceSigninDialog and libSceWebBrowserDialog: the PSN sign-in and the system browser.
//! Each library is started and ended and reports its status; with no surface to show a
//! dialog on (and no PSN to sign in to), an open with a parameter stops by name, so no dialog
//! ever runs: a close answers NOT_RUNNING and a result NOT_FINISHED.
//!
//! reference-matched: AnyPS5 `libSceSigninDialog/Export.cpp:47-74` (no dialog service: a
//! second start ALREADY_INITIALIZED, an open or an end before a start NOT_INITIALIZED, a null
//! parameter ARG_NULL; AnyPS5 then finishes the sign-in at once, which would be a user's
//! answer nobody gave, so psxrs stops there), `libSceWebBrowserDialog/Export.cpp:97-159` (the
//! same life; a result's null pointer ARG_NULL first; a close of no running dialog
//! NOT_RUNNING).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{
    ALREADY_INITIALIZED, ARG_NULL, NOT_FINISHED, NOT_INITIALIZED, NOT_RUNNING, STATUS_INITIALIZED,
    STATUS_NONE,
};
use crate::{Registry, RegistryError, Value};

#[derive(Clone, Copy)]
enum Call {
    Initialize,
    Terminate,
    Open,
    UpdateStatus,
    Close,
    GetResult,
}

const SIGNIN: &str = "libSceSigninDialog";
const WEB: &str = "libSceWebBrowserDialog";
const CALLS: [(&str, &str, &str, Call); 10] = [
    (
        SIGNIN,
        "mlYGfmqE3fQ",
        "sceSigninDialogInitialize",
        Call::Initialize,
    ),
    (
        SIGNIN,
        "LXlmS6PvJdU",
        "sceSigninDialogTerminate",
        Call::Terminate,
    ),
    (SIGNIN, "JlpJVoRWv7U", "sceSigninDialogOpen", Call::Open),
    (
        SIGNIN,
        "Bw31liTFT3A",
        "sceSigninDialogUpdateStatus",
        Call::UpdateStatus,
    ),
    (
        WEB,
        "jqb7HntFQFc",
        "sceWebBrowserDialogInitialize",
        Call::Initialize,
    ),
    (
        WEB,
        "ocHtyBwHfys",
        "sceWebBrowserDialogTerminate",
        Call::Terminate,
    ),
    (WEB, "FraP7debcdg", "sceWebBrowserDialogOpen", Call::Open),
    (
        WEB,
        "h1dR-t5ISgg",
        "sceWebBrowserDialogUpdateStatus",
        Call::UpdateStatus,
    ),
    (WEB, "PSK+Eik919Q", "sceWebBrowserDialogClose", Call::Close),
    (
        WEB,
        "vCaW0fgVQmc",
        "sceWebBrowserDialogGetResult",
        Call::GetResult,
    ),
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let started = [SIGNIN, WEB].map(|library| (library, Arc::new(AtomicBool::new(false))));
    for (library, nid, name, call) in CALLS {
        let Some((_, started)) = started.iter().find(|(owner, _)| *owner == library) else {
            continue;
        };
        let started = Arc::clone(started);
        registry.register(
            library,
            nid,
            name,
            Arc::new(move |args| {
                let parameter = args.integer(0).unwrap_or(0);
                answer(name, call, &started, parameter).map(Value::Integer)
            }),
        )?;
    }
    Ok(())
}

fn answer(
    name: &'static str,
    call: Call,
    started: &AtomicBool,
    parameter: u64,
) -> Result<u64, RegistryError> {
    let open = started.load(Ordering::SeqCst);
    Ok(match call {
        Call::Initialize if started.swap(true, Ordering::SeqCst) => ALREADY_INITIALIZED,
        Call::Terminate if !started.swap(false, Ordering::SeqCst) => NOT_INITIALIZED,
        Call::Initialize | Call::Terminate => 0,
        Call::UpdateStatus if open => STATUS_INITIALIZED,
        Call::UpdateStatus => STATUS_NONE,
        Call::GetResult if parameter == 0 => ARG_NULL,
        Call::Open | Call::Close | Call::GetResult if !open => NOT_INITIALIZED,
        Call::Open if parameter == 0 => ARG_NULL,
        Call::Open => {
            let reason = "the front has no surface to show a dialog on";
            return Err(RegistryError::new(name, "dialog", reason));
        }
        Call::Close => NOT_RUNNING,
        Call::GetResult => NOT_FINISHED,
    })
}
