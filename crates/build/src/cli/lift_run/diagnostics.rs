//! Lightweight interactive-host counters. Snapshots are observational, not a stopped guest stack.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::constants::sample::GUEST_THREADS;

#[derive(Default)]
struct Thread {
    active: AtomicU64,
    calls: AtomicU64,
    caller: AtomicU64,
    import: AtomicU64,
}

#[derive(Default)]
pub(crate) struct Diagnostics {
    threads: Vec<Thread>,
    last_error: Mutex<String>,
}

static LIVE: OnceLock<Diagnostics> = OnceLock::new();

pub(crate) fn enable() {
    LIVE.get_or_init(Diagnostics::new);
}

#[cfg(windows)]
pub(crate) fn enter(thread: u64, import: usize, caller: u64) -> Option<Call<'static>> {
    LIVE.get()?.enter(thread, import, caller)
}

pub(crate) fn snapshot() -> String {
    LIVE.get().map(Diagnostics::snapshot).unwrap_or_default()
}

#[cfg(windows)]
pub(crate) struct Call<'a> {
    owner: &'a Diagnostics,
    thread: &'a Thread,
}

impl Diagnostics {
    fn new() -> Self {
        Self {
            threads: (0..GUEST_THREADS).map(|_| Thread::default()).collect(),
            last_error: Mutex::default(),
        }
    }

    #[cfg(windows)]
    fn enter(&self, thread: u64, import: usize, caller: u64) -> Option<Call<'_>> {
        let thread = self.threads.get(usize::try_from(thread).ok()?)?;
        thread.import.store(import as u64, Ordering::Relaxed);
        thread.caller.store(caller, Ordering::Relaxed);
        thread.calls.fetch_add(1, Ordering::Relaxed);
        thread.active.fetch_add(1, Ordering::Release);
        Some(Call {
            owner: self,
            thread,
        })
    }

    fn snapshot(&self) -> String {
        let mut text = String::new();
        for (id, thread) in self.threads.iter().enumerate() {
            let active = thread.active.load(Ordering::Acquire);
            let calls = thread.calls.load(Ordering::Relaxed);
            if calls != 0 {
                let import = thread.import.load(Ordering::Relaxed);
                let caller = thread.caller.load(Ordering::Relaxed);
                text.push_str(&format!(
                    "thread {id}: calls={calls} in_flight={active} \
                    latest_import_index={import} latest_caller={caller:#x}\n"
                ));
            }
        }
        if let Ok(error) = self.last_error.lock()
            && !error.is_empty()
        {
            text.push_str(&format!("latest_refusal {error}\n"));
        }
        text
    }
}

#[cfg(windows)]
impl Call<'_> {
    pub(crate) fn error(&self, error: &os::RegistryError) {
        if let Ok(mut latest) = self.owner.last_error.lock() {
            *latest = error.to_string();
        }
    }
}

#[cfg(windows)]
impl Drop for Call<'_> {
    fn drop(&mut self) {
        self.thread.active.fetch_sub(1, Ordering::Release);
    }
}

#[cfg(test)]
#[cfg(windows)]
mod tests {
    use super::*;
    #[test]
    fn actual_in_flight_import_and_refusal_survive_snapshot() {
        let diagnostics = Diagnostics::new();
        let call = diagnostics.enter(7, 23, 0x401234).expect("slot");
        let text = diagnostics.snapshot();
        assert!(text.contains("thread 7: calls=1 in_flight=1"));
        assert!(text.contains("latest_import_index=23 latest_caller=0x401234"));
        call.error(&os::RegistryError::new("fixture", "waiting", "refused"));
        drop(call);
        let text = diagnostics.snapshot();
        assert!(text.contains("calls=1 in_flight=0"));
        assert!(text.contains("latest_refusal") && text.contains("refused"));
    }
}
