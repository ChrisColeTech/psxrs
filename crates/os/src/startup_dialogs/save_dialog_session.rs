//! One guest dialog service; the UI never takes the guest-call mutex.

use super::{Call, CommonDialog, save_dialog::Probe, status};
use crate::{Args, PadInput, RegistryError, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[path = "save_dialog_abi.rs"]
mod abi;

const RUNNING: u64 = 2;
const FINISHED: u64 = 3;
const OPEN: &str = "sceSaveDataDialogOpen";
const RESULT: &str = "sceSaveDataDialogGetResult";

pub(crate) struct SaveSession {
    pad: Arc<PadInput>,
    root: PathBuf,
    icon: fn(&[u8]) -> bool,
    calls: Mutex<()>,
}

fn stopped() -> RegistryError {
    RegistryError::new(crate::LIFECYCLE_STOP, OPEN, "the choice surface has closed")
}

impl SaveSession {
    pub(crate) fn new(pad: Arc<PadInput>, root: PathBuf, icon: fn(&[u8]) -> bool) -> Self {
        Self {
            pad,
            root,
            icon,
            calls: Mutex::new(()),
        }
    }

    fn empty(&self, name: &'static str) -> Result<(), RegistryError> {
        match self.root.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(RegistryError::new(
                name,
                "save root",
                "requires a fresh isolated save root",
            )),
        }
    }

    pub(super) fn call(
        &self,
        call: Call,
        name: &'static str,
        args: &dyn Args,
        started: &AtomicBool,
        service: &CommonDialog,
        probe: &Probe,
    ) -> Result<Value, RegistryError> {
        let _guard = self
            .calls
            .lock()
            .map_err(|_| RegistryError::new(name, "dialog", "lock poisoned"))?;
        let parameter = args.integer(0).unwrap_or(0);
        let initialized = started.load(Ordering::SeqCst);
        let state = self.pad.choice_state().ok_or_else(stopped)?;
        let code = match call {
            Call::Initialize => status::initialize(started, service),
            Call::Terminate if initialized => {
                self.pad.end_choice();
                started.store(false, Ordering::SeqCst);
                service.used.store(false, Ordering::SeqCst);
                0
            }
            Call::Terminate => super::NOT_INITIALIZED,
            Call::Open if !initialized || state.0 => super::INVALID_STATE,
            Call::Open if parameter == 0 => super::ARG_NULL,
            Call::Open => {
                probe.observe(args, parameter);
                self.empty(OPEN)?;
                let cancel = abi::open(args, parameter, self.icon)?;
                if !self.pad.open_choice(cancel) {
                    return Err(stopped());
                }
                0
            }
            Call::UpdateStatus if state.0 => RUNNING,
            Call::UpdateStatus if state.1.is_some() => FINISHED,
            Call::UpdateStatus => u64::from(initialized),
            Call::GetResult => {
                let Some(selected) = state.1 else {
                    return Ok(Value::Integer(super::NOT_FINISHED));
                };
                if parameter == 0 {
                    return Ok(Value::Integer(super::ARG_NULL));
                }
                if selected {
                    self.empty(RESULT)?;
                }
                abi::write_result(args, parameter, selected)?;
                0
            }
            // A programmatic close must never become an implicit New selection.
            Call::OnRunning if state.0 => {
                return Err(RegistryError::new(
                    name,
                    "dialog",
                    "unsupported active list operation",
                ));
            }
            Call::OnRunning => super::NOT_RUNNING,
            Call::IsReadyToDisplay => super::READY,
        };
        Ok(Value::Integer(code))
    }
}

#[cfg(test)]
#[path = "tests/save_dialog_session.rs"]
mod tests;
