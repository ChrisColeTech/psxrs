//! The control pipe on a non-Windows host. M3 replaces this refusal with a Unix-domain socket; until
//! then the shell starts without a control pipe and says so in the log by name.

use std::sync::mpsc::Sender;

use crate::constants::control;
use crate::model::control::Request;
use crate::services::log::Logger;

/// Starts a control pipe: on this host there is none yet, so the run logs the refusal.
pub fn start(_sender: Sender<Request>, logger: Logger) {
    logger.line(&format!("control pipe: {}", control::NO_PIPE));
}
