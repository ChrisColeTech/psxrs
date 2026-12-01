use std::collections::{BTreeMap, BTreeSet, VecDeque};

use iced_x86::Instruction;

use crate::constants::MAX_FUNCTIONS;
use crate::model::{ElfImage, Error};

pub fn check_functions(image: &ElfImage, count: usize, at: u64) -> Result<(), Error> {
    if count > MAX_FUNCTIONS {
        return Err(Error::new(
            &image.file,
            at,
            "function roots",
            "function limit exceeded",
        ));
    }
    Ok(())
}

/// Queues a block that was not queued before; it starts with the path that led to it.
pub fn add_target(
    image: &ElfImage,
    target: u64,
    blocks: &mut VecDeque<u64>,
    queued: &mut BTreeSet<u64>,
    histories: &mut BTreeMap<u64, Vec<Instruction>>,
    history: &[Instruction],
) {
    if image.executable_segment(target).is_some() && queued.insert(target) {
        if !history.is_empty() {
            histories.insert(target, history.to_vec());
        }
        blocks.push_back(target);
    }
}
