use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryError {
    pub kind: &'static str,
    pub import: String,
    pub detail: String,
}

impl RegistryError {
    pub fn new(kind: &'static str, import: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            kind,
            import: import.into(),
            detail: detail.into(),
        }
    }
}

impl Display for RegistryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} {}: {}", self.kind, self.import, self.detail)
    }
}

impl std::error::Error for RegistryError {}
