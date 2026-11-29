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
