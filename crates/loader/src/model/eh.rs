//! Unwind metadata needed by lifted guest exception handling.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cie {
    pub address: u64,
    pub augmentation: String,
    pub code_alignment: u64,
    pub data_alignment: i64,
    pub return_register: u64,
    pub fde_encoding: u8,
    pub lsda_encoding: Option<u8>,
    pub personality: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fde {
    pub address: u64,
    pub cie: usize,
    pub start: u64,
    pub size: u64,
    pub lsda_address: Option<u64>,
    pub lsda: Option<Lsda>,
}

/// How many records there were, and the signs that a record's function was removed
/// (`formats::eh_table`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FdeSigns {
    pub records: u64,
    /// The header's table passed every check, so what it lists decides. If not, a start of 0 does.
    pub header_usable: bool,
    pub zero_and_unlisted: u64,
    pub zero_only: u64,
    pub unlisted_only: u64,
    /// Records that were removed and have an LSDA.
    pub removed_lsdas: u64,
    /// Records with neither deciding sign whose range is not all in executable memory. Dropped.
    pub outside_code: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lsda {
    pub address: u64,
    pub landing_pad_base: u64,
    pub call_sites: Vec<CallSite>,
    pub actions: Vec<Action>,
    pub types: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallSite {
    pub start: u64,
    pub length: u64,
    pub landing_pad: Option<u64>,
    pub action: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    pub filter: i64,
    pub next: Option<usize>,
}
