//! Large copies to and from guest memory, a step at a time: a backend's memory request has a
//! size limit (the lift transport carries each as one text line).

use crate::{Args, RegistryError};

/// The step the file calls use too.
const STEP: usize = 4096;

pub(crate) fn copy_in(args: &dyn Args, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
    for (index, part) in bytes.chunks(STEP).enumerate() {
        args.write_memory(address + (index * STEP) as u64, part)?;
    }
    Ok(())
}

pub(crate) fn copy_out(
    args: &dyn Args,
    address: u64,
    bytes: &mut [u8],
) -> Result<(), RegistryError> {
    for (index, part) in bytes.chunks_mut(STEP).enumerate() {
        args.read_memory(address + (index * STEP) as u64, part)?;
    }
    Ok(())
}
