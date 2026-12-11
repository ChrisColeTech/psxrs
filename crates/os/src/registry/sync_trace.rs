//! Opt-in call-site tracing for one thread's synchronization calls, including condition waits.
use super::{Call, Entry};
use crate::{RegistryError, Value};

/// Snapshot at registry construction; disabled calls never query the environment.
#[derive(Clone)]
pub(super) struct Config(Option<u64>);

impl Default for Config {
    fn default() -> Self {
        Self(
            std::env::var("PSXRS_DIAG_SYNC_THREAD")
                .ok()
                .and_then(|text| text.parse().ok()),
        )
    }
}

pub(super) struct Trace(String);

pub(super) fn enter(config: &Config, call: &Call<'_>, entry: Option<&Entry>) -> Option<Trace> {
    if config.0 != Some(call.thread) {
        return None;
    }
    let name = &entry?.name;
    if !name.contains("Mutex") && !name.contains("Cond") {
        return None;
    }
    let words: Vec<_> = (0..3)
        .map(|index| {
            let pointer = call.args.integer(index).unwrap_or(0);
            let mut bytes = [0; 8];
            let value = call
                .args
                .read_memory(pointer, &mut bytes)
                .ok()
                .map(|()| u64::from_le_bytes(bytes));
            format!("{pointer:#x}->{value:x?}")
        })
        .collect();
    let site = format!(
        "{name} thread={} caller={:#x} args={}",
        call.thread,
        call.caller,
        words.join(",")
    );
    eprintln!("diag sync enter {site}");
    Some(Trace(site))
}

impl Trace {
    pub(super) fn leave(self, result: &Result<Value, RegistryError>) {
        eprintln!("diag sync leave {} result={result:x?}", self.0);
    }
}
