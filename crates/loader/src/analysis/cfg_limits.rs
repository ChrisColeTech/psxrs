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
