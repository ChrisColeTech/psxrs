//! What guest memory's write watch says about a range since an earlier look at it
//! (docs/waves/READS.md, W-READS' option (g)). Only the lifted runner's memory can answer; any
//! other `GuestAccess` answers that it doesn't know, and the caller reads in full.

/// When a range was looked at: the number of the report made then, and the layout (the count
/// of `MAP`, `UNMAP` and `PROTECT` requests started; a value no later look gives while one was
/// under way). Bytes read after a look are what memory held at that look or later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    pub epoch: u64,
    pub layout: u64,
}

/// The answer to one look: its stamp (none when memory can't say), and whether no page of
/// the range was written, and no mapping changed, since the stamp it was given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watched {
    pub stamp: Option<Stamp>,
    pub unchanged: bool,
}

impl Watched {
    /// Memory that can't say: no stamp, and never unchanged.
    pub fn unknown() -> Self {
        Self::default()
    }
}
