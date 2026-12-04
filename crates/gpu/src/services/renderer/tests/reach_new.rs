//! The tests' way to make a `Reach` from index bytes. Draws find their ends in
//! `bindings::indices`, kept with unchanged index bytes since S7c-4, and use `Reach::indexed`.

use ash::vk;

use super::{Reach, index_ends};
use crate::services::measured::{Span, spent};

impl Reach {
    /// From the draw's index bytes (each index counts), or `count` generated indices;
    /// `offset` is the fetch shader's vertex offset.
    pub fn new(
        indices: Option<&(Vec<u8>, vk::IndexType)>,
        count: u32,
        offset: i32,
        instances: u32,
    ) -> Self {
        let ends = match indices {
            Some((bytes, kind)) => spent(Span::IndexRange, || index_ends(bytes, *kind)),
            None => count.checked_sub(1).map(|last| (0, last)),
        };
        Self::indexed(ends, offset, instances)
    }
}
