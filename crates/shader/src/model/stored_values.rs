//! The images and the buffers a program stores to, by value (`model/mod.rs`): a draw binds an
//! image as a storage image (and writes it back) and a buffer as its guest memory itself
//! (`docs/waves/M7.md` §20).

use std::collections::HashSet;

use super::{Operation, Program, ValueId};

pub(crate) fn stored_values(program: &Program) -> (HashSet<ValueId>, HashSet<ValueId>) {
    let (mut images, mut buffers) = (HashSet::new(), HashSet::new());
    for operation in &program.block {
        match operation {
            Operation::StoreTexel { image, .. } => {
                images.insert(*image);
            }
            Operation::StoreDword { resource, .. } => {
                buffers.insert(*resource);
            }
            _ => {}
        }
    }
    (images, buffers)
}
