//! Per-run observation of the save and dialog bindings. Only static names and scalar
//! metadata: neither Args nor the error's path/detail belongs in this diagnostic.

use os::{BoundCall, BoundImport, Registry, RegistryError, Value};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

const SAVE: &str = "libSceSaveData";
const DIALOG: &str = "libSceSaveDataDialog";
const COMMON: &str = "libSceCommonDialog";
const MESSAGE: &str = "libSceMsgDialog";
const ERROR: &str = "libSceErrorDialog";
const OPS: [(&str, &str, &str); 22] = [
    (SAVE, "TywrFKCoLGY", "sceSaveDataInitialize3"),
    (SAVE, "dyIhnXq-0SM", "sceSaveDataDirNameSearch"),
    (SAVE, "0z45PIH+SNI", "sceSaveDataMount2"),
    (SAVE, "WAzWTZm1H+I", "sceSaveDataTransferringMount"),
    (SAVE, "c88Yy54Mx0w", "sceSaveDataSaveIcon"),
    (SAVE, "85zul--eGXs", "sceSaveDataSetParam"),
    (SAVE, "BMR4F-Uek3E", "sceSaveDataUmount"),
    (SAVE, "S1GkePI17zQ", "sceSaveDataDelete"),
    (SAVE, "yKDy8S5yLA0", "sceSaveDataTerminate"),
    (DIALOG, "s9e3+YpRnzw", "sceSaveDataDialogInitialize"),
    (DIALOG, "4tPhsP6FpDI", "sceSaveDataDialogOpen"),
    (DIALOG, "KK3Bdg1RWK0", "sceSaveDataDialogUpdateStatus"),
    (DIALOG, "yEiJ-qqr6Cg", "sceSaveDataDialogGetResult"),
    (DIALOG, "YuH2FA7azqQ", "sceSaveDataDialogTerminate"),
    (COMMON, "uoUpLGNkygk", "sceCommonDialogInitialize"),
    (MESSAGE, "lDqxaY1UbEo", "sceMsgDialogInitialize"),
    (MESSAGE, "b06Hh0DPEaE", "sceMsgDialogOpen"),
    (MESSAGE, "6fIC3XKt2k0", "sceMsgDialogUpdateStatus"),
    (ERROR, "I88KChlynSs", "sceErrorDialogInitialize"),
    (ERROR, "M2ZF-ClLhgY", "sceErrorDialogOpen"),
    (ERROR, "WWiGuh9XfgQ", "sceErrorDialogUpdateStatus"),
    (ERROR, "9XAxK2PMwk8", "sceErrorDialogTerminate"),
];

// Four pairs and one additional fault per operation, even if another polls forever.
const DETAIL: u64 = 4;

#[derive(Default)]
struct Counts {
    attempts: u64,
    returns: u64,
    faults: u64,
    omitted: u64,
    late_fault: bool,
}

struct State {
    start: Instant,
    counts: [Counts; OPS.len()],
    write: Box<dyn Fn(&str) + Send + Sync>,
}

impl State {
    fn line(&self, index: usize, event: std::fmt::Arguments<'_>) {
        let (library, nid, name) = OPS[index];
        let us = self.start.elapsed().as_micros();
        (self.write)(&format!(
            "save-trace us={us} {library}:{nid} {name} {event}\n"
        ));
    }

    fn begin(&mut self, i: usize, thread: u64, caller: u64) -> u64 {
        let n = self.counts[i].attempts.saturating_add(1);
        self.counts[i].attempts = n;
        if n <= DETAIL {
            self.line(
                i,
                format_args!("attempt={n} thread={thread} caller={caller:#x}"),
            );
        }
        n
    }

    fn end(&mut self, i: usize, n: u64, result: &Result<Value, RegistryError>) {
        let c = &mut self.counts[i];
        let extra = result.is_err() && n > DETAIL && !c.late_fault;
        c.late_fault |= extra;
        if result.is_err() {
            c.faults = c.faults.saturating_add(1);
        } else {
            c.returns = c.returns.saturating_add(1);
        }
        if n > DETAIL && !extra {
            c.omitted = c.omitted.saturating_add(1);
            return;
        }
        match result {
            Ok(Value::Integer(code)) => self.line(i, format_args!("end={n} return={code:#x}")),
            Ok(Value::Float(_)) => self.line(i, format_args!("end={n} return=float")),
            Err(error) => self.line(i, format_args!("end={n} fault={:?}", error.kind)),
        }
    }
}

pub(super) struct Trace(Option<Box<Mutex<State>>>);

impl Trace {
    pub fn new() -> Self {
        let setting = std::env::var("PSXRS_DIAG_SAVE").ok();
        Self::configured(setting.as_deref(), super::trace::write)
    }

    fn configured(setting: Option<&str>, write: impl Fn(&str) + Send + Sync + 'static) -> Self {
        Self((setting == Some("1")).then(|| {
            let start = Instant::now();
            write("save-trace us=0 begin backend=lift\n");
            Box::new(Mutex::new(State {
                start,
                counts: Default::default(),
                write: Box::new(write),
            }))
        }))
    }

    pub fn call(
        &self,
        registry: &Registry,
        import: &BoundImport,
        call: BoundCall<'_>,
    ) -> Result<Value, RegistryError> {
        let dispatch = || registry.call_bound(import, call);
        let Some(state) = &self.0 else {
            return dispatch();
        };
        let library = import.module();
        if !matches!(library, SAVE | DIALOG | COMMON | MESSAGE | ERROR) {
            return dispatch();
        }
        let Some(i) = OPS
            .iter()
            .position(|&(l, n, _)| l == library && n == import.nid())
        else {
            return dispatch();
        };
        let lock = || state.lock().unwrap_or_else(PoisonError::into_inner);
        let n = lock().begin(i, call.thread, call.caller);
        let result = dispatch();
        lock().end(i, n, &result);
        result
    }

    pub fn report(&self) {
        let Some(state) = &self.0 else { return };
        let state = state.lock().unwrap_or_else(PoisonError::into_inner);
        for (i, c) in state.counts.iter().enumerate() {
            state.line(
                i,
                format_args!(
                    "summary attempts={} returns={} faults={} omitted_attempts={} omitted_ends={}",
                    c.attempts,
                    c.returns,
                    c.faults,
                    c.attempts.saturating_sub(DETAIL),
                    c.omitted
                ),
            );
        }
        let us = state.start.elapsed().as_micros();
        (state.write)(&format!("save-trace us={us} snapshot-end\n"));
    }
}

#[cfg(test)]
#[path = "tests/save_trace.rs"]
mod tests;
