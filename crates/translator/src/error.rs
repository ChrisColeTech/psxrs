use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TranslateError {
    pub address: u64,
    pub field: &'static str,
    pub detail: String,
}

impl TranslateError {
    pub fn new(address: u64, field: &'static str, detail: impl Into<String>) -> Self {
        Self {
            address,
            field,
            detail: detail.into(),
        }
    }
}

impl Display for TranslateError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "x86 function at {:#x}: {}: {}",
            self.address, self.field, self.detail
        )
    }
}

impl std::error::Error for TranslateError {}
