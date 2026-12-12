//! The bytes a draw request holds (`request.rs`): a stream's or a copied buffer's, and what a
//! binding puts in the draw's memory.

use super::{Bound, StreamBytes};

impl std::ops::Deref for StreamBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Self::Read(bytes) => bytes,
            Self::Kept(bytes) => bytes,
        }
    }
}

impl From<Vec<u8>> for StreamBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Read(bytes)
    }
}

impl Bound {
    /// The bytes a copied buffer or the draw words put in the draw's memory; `None` for any
    /// other binding.
    pub fn buffer_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Storage(bytes) => Some(bytes),
            Self::Words(bytes) => Some(bytes),
            _ => None,
        }
    }
}
