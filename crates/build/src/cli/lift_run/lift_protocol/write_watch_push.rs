//! Push-model write tracking (docs/12 F2, docs/waves/AUDIT-EXEC.md), the default
//! (`PSXRS_LIFT_TRACK=watch` keeps the write watch): a look's report comes from the shared tracking block instead of
//! `NtGetWriteWatch`. A page that is **armed** (read-only in the runner since a look reported it,
//! so its first write faults and disarms it) was not written since; any other page was, or is not
//! tracked, and is reported written. The policy is `write_watch_harvest.rs`.

use std::ops::RangeInclusive;

use super::harvest::{Block, Counts, Hot, disarmed, harvest};
use crate::constants::guest::WATCH_PAGE;

/// Looks between two `lift track` lines on stderr.
const EVERY: u64 = 200_000;

/// Shared with host writes, which disarm through the block's stripe locks.
pub(crate) struct Push {
    block: Box<dyn Block>,
}

/// Only a destructive report uses these. The pages lock already serializes
/// every report and its recording, including all unions of a batched look.
#[derive(Default)]
pub(super) struct State {
    hot: Hot,
    counts: Counts,
}

impl Push {
    #[cfg(windows)]
    pub(crate) fn new(block: Box<dyn Block>) -> Self {
        Self { block }
    }

    /// Whether the runner has the block mapped and its handler installed. An image linked
    /// before the block existed never is, and its looks keep the write watch.
    pub(crate) fn ready(&self) -> bool {
        self.block.ready()
    }

    /// A look's report over `pages`: the written ones as runner addresses (`base` + page × page
    /// size), as `NtGetWriteWatch` lists them. Called under the tracker's lock.
    fn report(&self, state: &mut State, base: u64, pages: RangeInclusive<u64>, out: &mut Vec<u64>) {
        let State { hot, counts } = state;
        out.clear();
        harvest(&*self.block, hot, (base, pages), out, counts);
        for page in out {
            *page = base + *page * WATCH_PAGE;
        }
        if counts.0[0].is_multiple_of(EVERY) {
            let [looks, written, armed, calls, hot, clean] = counts.0;
            let faults = self.block.faults();
            eprintln!(
                "lift track: {looks} looks, {written} pages reported written, {armed} armed in \
                 {calls} protection calls, {hot} hot pages left unarmed, {faults} runner faults, \
                 {clean} clean stripes passed"
            );
        }
    }

    /// Runs a host write into guest `pages` (runner base `base`) with them disarmed.
    pub(crate) fn disarmed<T>(
        &self,
        base: u64,
        pages: RangeInclusive<u64>,
        write: impl FnOnce() -> T,
    ) -> T {
        match self.block.ready() {
            true => disarmed(&*self.block, (base, pages), write),
            false => write(),
        }
    }
}

impl super::Tracker {
    /// A tracker that reports from the block once the runner says it is ready.
    pub(crate) fn with_push(push: Push) -> Self {
        Self {
            push: Some(push),
            ..Self::default()
        }
    }

    pub(crate) fn push(&self) -> Option<&Push> {
        self.push.as_ref()
    }

    /// The written pages of `pages` as runner addresses, from the block when it is ready, or
    /// else from the write watch. Called under the tracker's lock, inside `Pages::report`.
    pub(super) fn query(
        &self,
        state: &mut State,
        memory: &crate::services::platform::ProcessMemory,
        base: u64,
        pages: RangeInclusive<u64>,
        written: &mut Vec<u64>,
    ) -> Result<(), String> {
        if let Some(push) = self.push.as_ref().filter(|push| push.ready()) {
            push.report(state, base, pages, written);
            return Ok(());
        }
        let start = base + pages.start() * WATCH_PAGE;
        let size = (pages.end() - pages.start() + 1) * WATCH_PAGE;
        memory.written(start, size as usize, written)
    }
}

#[cfg(windows)]
impl Block for crate::services::platform::TrackBlock {
    fn ready(&self) -> bool {
        self.ready()
    }
    fn faults(&self) -> u64 {
        self.faults()
    }
    fn lock(&self, stripe: u64) -> bool {
        self.lock(stripe)
    }
    fn unlock(&self, stripe: u64) {
        self.unlock(stripe)
    }
    fn armed(&self, page: u64) -> bool {
        self.page_bit(crate::constants::track::ARMED, page)
    }
    fn armed_word(&self, word: u64) -> u64 {
        self.page_word(crate::constants::track::ARMED, word)
    }
    fn plain(&self, page: u64) -> bool {
        self.page_bit(crate::constants::track::PLAIN, page)
    }
    fn set_armed(&self, page: u64, on: bool) {
        self.set_page_bit(crate::constants::track::ARMED, page, on)
    }
    fn set_plain(&self, page: u64, on: bool) {
        self.set_page_bit(crate::constants::track::PLAIN, page, on)
    }
    fn protect(&self, base: u64, page: u64, count: u64, writable: bool) -> bool {
        os::watch::looks::time(os::watch::looks::Part::Protect, || {
            self.protect(base, page, count, writable)
        })
    }
    fn clean_word(&self, word: u64) -> u64 {
        self.page_word(crate::constants::track::CLEAN, word)
    }
    fn set_clean(&self, stripe: u64, on: bool) {
        self.set_page_bit(crate::constants::track::CLEAN, stripe, on)
    }
}

/// The block shared with the guest-memory mirror (`GuestView`).
impl<T: Block> Block for std::sync::Arc<T> {
    fn ready(&self) -> bool {
        T::ready(self)
    }
    fn faults(&self) -> u64 {
        T::faults(self)
    }
    fn lock(&self, stripe: u64) -> bool {
        T::lock(self, stripe)
    }
    fn unlock(&self, stripe: u64) {
        T::unlock(self, stripe)
    }
    fn armed(&self, page: u64) -> bool {
        T::armed(self, page)
    }
    fn armed_word(&self, word: u64) -> u64 {
        T::armed_word(self, word)
    }
    fn plain(&self, page: u64) -> bool {
        T::plain(self, page)
    }
    fn set_armed(&self, page: u64, on: bool) {
        T::set_armed(self, page, on)
    }
    fn set_plain(&self, page: u64, on: bool) {
        T::set_plain(self, page, on)
    }
    fn protect(&self, base: u64, page: u64, count: u64, writable: bool) -> bool {
        T::protect(self, base, page, count, writable)
    }
    fn clean_word(&self, word: u64) -> u64 {
        T::clean_word(self, word)
    }
    fn set_clean(&self, stripe: u64, on: bool) {
        T::set_clean(self, stripe, on)
    }
}
