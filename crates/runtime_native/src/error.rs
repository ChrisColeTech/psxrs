use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeError {
    pub operation: &'static str,
    pub name: String,
    pub detail: String,
}

impl RuntimeError {
    pub fn new(
        operation: &'static str,
        name: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            operation,
            name: name.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {}: {}",
            self.operation, self.name, self.detail
        )
    }
}

impl std::error::Error for RuntimeError {}

impl From<crate::ProbeError> for RuntimeError {
    fn from(error: crate::ProbeError) -> Self {
        Self::new(error.operation, "Windows", error.to_string())
    }
}
