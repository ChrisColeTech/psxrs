//! Counting samples by place, and the report's lines.

use std::collections::HashMap;

use super::marks::Mark;
use super::modules::Modules;
use super::symbols::{Place, Symbols};

/// Where one sample was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Key {
    /// Inside an import (HLE), by import and guest call site.
    Import(Mark),
    /// In lifted code, by the function's guest address.
    Lifted(u64),
    /// In the runner, by symbol index.
    Image(usize),
    /// In a system library or a lifted part, outside any import, by module and export
    /// (`modules.rs`).
    Outside(u16, u32),
}

impl Key {
    /// `module` is the module and export of a place outside the image.
    pub(crate) fn of(mark: Option<Mark>, place: Place, module: (u16, u32)) -> Self {
        match (mark, place) {
            (Some(mark), _) => Self::Import(mark),
            (None, Place::Lifted(address)) => Self::Lifted(address),
            (None, Place::Image(index)) => Self::Image(index),
            (None, Place::Outside) => Self::Outside(module.0, module.1),
        }
    }
}

/// One thread's samples over a span.
#[derive(Default)]
pub(crate) struct Tally {
    counts: HashMap<Key, u64>,
    samples: u64,
}

/// How a report names things it doesn't hold: symbols, and import indexes.
pub(crate) struct Names<'a> {
    pub symbols: &'a Symbols,
    pub imports: &'a [String],
    pub modules: &'a Modules,
}

fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 * 100.0 / whole as f64
    }
}

impl Tally {
    pub(crate) fn add(&mut self, key: Key) {
        *self.counts.entry(key).or_default() += 1;
        self.samples += 1;
    }

    #[cfg(test)]
    pub(crate) fn samples(&self) -> u64 {
        self.samples
    }

    #[cfg(test)]
    pub(crate) fn count(&self, key: Key) -> u64 {
        self.counts.get(&key).copied().unwrap_or_default()
    }

    /// The places with the most samples, most first (equal counts by key, so it is stable).
    pub(crate) fn top(&self, shown: usize) -> Vec<(Key, u64)> {
        let mut all: Vec<_> = self
            .counts
            .iter()
            .map(|(&key, &count)| (key, count))
            .collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        all.truncate(shown);
        all
    }

    fn share(&self, keep: impl Fn(&Key) -> bool) -> u64 {
        self.counts
            .iter()
            .filter(|(key, _)| keep(key))
            .map(|(_, count)| count)
            .sum()
    }

    /// `thread=<id> samples=<n> hle=.. lifted=.. runner=.. outside=..; top: ..`, without a
    /// line end.
    pub(crate) fn line(&self, thread: u64, shown: usize, names: &Names<'_>) -> String {
        let whole = self.samples;
        let part = |count: u64| format!("{count} ({:.1}%)", percent(count, whole));
        let hle = self.share(|key| matches!(key, Key::Import(_)));
        let lifted = self.share(|key| matches!(key, Key::Lifted(_)));
        let image = self.share(|key| matches!(key, Key::Image(_)));
        let outside = self.share(|key| matches!(key, Key::Outside(..)));
        let top: Vec<String> = self
            .top(shown)
            .into_iter()
            .map(|(key, count)| {
                format!(
                    "{count} {:.1}% {}",
                    percent(count, whole),
                    label(key, names)
                )
            })
            .collect();
        format!(
            "thread={thread} samples={whole} hle={} lifted={} runner={} outside={}; top: {}",
            part(hle),
            part(lifted),
            part(image),
            part(outside),
            top.join(", ")
        )
    }
}

pub(crate) fn label(key: Key, names: &Names<'_>) -> String {
    match key {
        Key::Import(mark) => {
            let import = names.imports.get(mark.index).map_or("?", String::as_str);
            format!("hle {import} from {:x}", mark.caller)
        }
        Key::Lifted(address) => format!("f_{address:x}"),
        Key::Image(index) => format!("runner {}", names.symbols.name(index)),
        Key::Outside(module, export) => {
            format!("outside {}", names.modules.name((module, export)))
        }
    }
}

#[cfg(test)]
#[path = "../../tests/sampler_tally.rs"]
mod tests;
