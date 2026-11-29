//! Read-only package VFS values.

/// Metadata for one regular file exposed from a package inner image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VfsStat {
    pub path: String,
    pub size: u64,
}
