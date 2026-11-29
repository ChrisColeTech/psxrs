//! Loader failures with source, offset, and field context.

/// A strict format, source, or analysis failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub file: String,
    pub offset: u64,
    pub field: String,
    pub reason: String,
}

impl Error {
    pub fn new(
        file: impl Into<String>,
        offset: u64,
        field: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            offset,
            field: field.into(),
            reason: reason.into(),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            output,
            "{}: at 0x{:x}, field {}: {}",
            self.file, self.offset, self.field, self.reason
        )
    }
}

impl std::error::Error for Error {}

impl From<psxrs_package::Error> for Error {
    fn from(value: psxrs_package::Error) -> Self {
        let reason = value.to_string();
        Self::new(value.file, value.offset, value.field, reason)
    }
}
