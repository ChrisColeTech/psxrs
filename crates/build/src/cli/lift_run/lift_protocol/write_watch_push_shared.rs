//! The tracking block shared with the guest-memory mirror (`GuestView`): an `Arc` of a block is
//! the block (`write_watch_push.rs`).

use super::Block;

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
