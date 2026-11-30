use super::Generation;

#[derive(Debug, Eq, PartialEq)]
pub enum Error {
    Decode {
        generation: Generation,
        offset: usize,
        field: &'static str,
        reason: String,
    },
    InvalidMetadata(&'static str),
    InvalidIr(String),
    MissingUserSgpr {
        base: u8,
        available: usize,
    },
    Spirv(String),
}

impl Error {
    pub(crate) fn decode(
        generation: Generation,
        offset: usize,
        field: &'static str,
        reason: impl Into<String>,
    ) -> Self {
        Self::Decode {
            generation,
            offset,
            field,
            reason: reason.into(),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Decode {
                generation,
                offset,
                field,
                reason,
            } => write!(
                formatter,
                "{generation} shader at byte 0x{offset:x}, field {field}: {reason}"
            ),
            Self::InvalidMetadata(reason) => write!(formatter, "shader metadata: {reason}"),
            Self::InvalidIr(reason) => write!(formatter, "shader IR: {reason}"),
            Self::MissingUserSgpr { base, available } => write!(
                formatter,
                "shader resource at user SGPR s{base}: descriptor needs more than the {available} \
                 words available"
            ),
            Self::Spirv(reason) => write!(formatter, "SPIR-V backend: {reason}"),
        }
    }
}

impl std::error::Error for Error {}
