//! A buffer bound from guest memory itself (`Bound::Guest`).

/// A buffer's range of guest memory as this process holds it (`platform::HostSpan`): the
/// import starts at host address `base` and covers `import` bytes, the range is `bytes` long
/// from `offset` into it, and `removals` is how many times memory had been taken away when it
/// was found (an import made at another count is not used for it). `stored` is the range's
/// guest address when the program stores to it: the device writes it, which its batch's end
/// tells the write watch (`os::watch::device_wrote`, `platform/render/ending.rs`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GuestRange {
    pub base: usize,
    pub offset: u64,
    pub bytes: u64,
    pub import: u64,
    pub removals: u64,
    pub stored: Option<u64>,
    /// The range's guest address: a host write there must come after the draw has run
    /// (`live_reads.rs`).
    pub address: u64,
}
