use std::fmt;

/// Every failure names the file, the offset and the field, and says why (docs/00, data rules).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub file: String,
    pub offset: u64,
    pub field: String,
    pub reason: Reason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The leading bytes are not the magic this format starts with.
    BadMagic { expected: [u8; 4], found: [u8; 4] },
    /// The leading u64 is not the magic this format starts with (the PFS superblock).
    BadMagic64 { expected: u64, found: u64 },
    /// A header field contradicts the file: a count or size that does not fit the file's length.
    FieldOutOfRange,
    /// The file ends before a field the header promises.
    Truncated,
    /// A path or name leaves the container (`..`, an absolute path), or an entry name is not valid.
    UnsafePath,
    /// A kind of source this build does not read yet (retail packages, encrypted SELF).
    Unsupported(&'static str),
    /// A format feature named on the spot that this build refuses (a Kraken entropy codec, an
    /// inner-PFS layout): reported with its name or number, never guessed.
    UnsupportedFeature(String),
    /// The path is not a source any reader recognises.
    NotASource,
    /// A patch package without its application package (same title id) in the same folder: the
    /// patch alone is not the game.
    MissingBase,
}

impl Error {
    pub fn new(
        file: impl Into<String>,
        offset: u64,
        field: impl Into<String>,
        reason: Reason,
    ) -> Self {
        Self {
            file: file.into(),
            offset,
            field: field.into(),
            reason,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: at 0x{:x}, field {}: ",
            self.file, self.offset, self.field
        )?;
        match &self.reason {
            Reason::BadMagic { expected, found } => {
                write!(f, "bad magic, expected ")?;
                for b in expected {
                    write!(f, "{b:02X}")?;
                }
                write!(f, ", found ")?;
                for b in found {
                    write!(f, "{b:02X}")?;
                }
                Ok(())
            }
            Reason::BadMagic64 { expected, found } => {
                write!(f, "bad magic, expected {expected:#x}, found {found:#x}")
            }
            Reason::FieldOutOfRange => write!(f, "value out of range for this file"),
            Reason::Truncated => write!(f, "file ends inside this field"),
            Reason::UnsafePath => write!(f, "path leaves the container"),
            Reason::Unsupported(what) => write!(f, "unsupported in this build: {what}"),
            Reason::UnsupportedFeature(what) => write!(f, "unsupported in this build: {what}"),
            Reason::NotASource => write!(f, "not a PlayStation source this build reads"),
            Reason::MissingBase => write!(
                f,
                "a patch package needs its application package in the same folder"
            ),
        }
    }
}

impl std::error::Error for Error {}
