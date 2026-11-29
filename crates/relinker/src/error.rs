use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RelinkError {
    pub file: String,
    pub offset: u64,
    pub field: &'static str,
    pub detail: String,
}

impl RelinkError {
    pub fn new(
        file: impl Into<String>,
        offset: u64,
        field: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            offset,
            field,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for RelinkError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "{} at {:#x}, {}: {}",
            self.file, self.offset, self.field, self.detail
        )
    }
}

impl std::error::Error for RelinkError {}

impl From<loader::Error> for RelinkError {
    fn from(error: loader::Error) -> Self {
        Self::new("loader", 0, "executable", error.to_string())
    }
}

impl From<package::Error> for RelinkError {
    fn from(error: package::Error) -> Self {
        Self::new("source", 0, "package", error.to_string())
    }
}
