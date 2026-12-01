use super::Generation;

#[derive(Debug, Eq, PartialEq)]
pub enum Error {
    Decode {
        generation: Generation,
        offset: usize,
        field: &'static str,
        reason: String,
    },
    /// A file that holds shaders is not laid out as expected at byte `offset`.
    Container {
        file: String,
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
    /// Nothing is mapped at an address the draw's scalar loads read.
    UnmappedAddress(u64),
    /// A formatted load can read further than a module can count.
    FetchReach {
        address: u64,
        bytes: u64,
    },
    /// A module stores to memory, and nothing shows that its threads, and whatever else runs
    /// with it, can't race.
    Dispatch(String),
    Spirv(String),
}

/// Why a program's loops are not translated: the branch at byte `offset` and what it does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlowRefusal {
    pub offset: usize,
    pub reason: &'static str,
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
            Self::Container {
                file,
                offset,
                field,
                reason,
            } => write!(
                formatter,
                "{file} at byte 0x{offset:x}, field {field}: {reason}"
            ),
            Self::InvalidMetadata(reason) => write!(formatter, "shader metadata: {reason}"),
            Self::InvalidIr(reason) => write!(formatter, "shader IR: {reason}"),
            Self::MissingUserSgpr { base, available } => write!(
                formatter,
                "shader resource at user SGPR s{base}: descriptor needs more than the {available} \
                 words available"
            ),
            Self::UnmappedAddress(address) => {
                write!(
                    formatter,
                    "a scalar load reads unmapped memory at 0x{address:x}"
                )
            }
            Self::FetchReach { address, bytes } => write!(
                formatter,
                "a formatted load from 0x{address:x} can reach 0x{bytes:x} bytes"
            ),
            Self::Dispatch(reason) => write!(formatter, "dispatch check: {reason}"),
            Self::Spirv(reason) => write!(formatter, "SPIR-V backend: {reason}"),
        }
    }
}

impl std::error::Error for Error {}
