//! The gfx7 compute programs seen so far, each by a number (FLWIN-SPEED C5). A dispatch's key
//! held the program's whole code, which every dispatch copied three or four times and hashed
//! with SipHash in each of the lane path's, the wave model's and the write plans' maps (a
//! dispatch cost about 40 µs of the command thread at First Light's pier). Now the code is
//! hashed once a dispatch, copied only the first time it is seen, and the maps key by its
//! number. Two codes have one number exactly when their bytes are equal.

use crate::services::kept::KeyMap;

#[derive(Default)]
pub(super) struct Codes(KeyMap<Vec<u8>, u32>);

impl Codes {
    /// `code`'s number: the one it was given when first seen, else the next.
    pub fn number(&mut self, code: &[u8]) -> u32 {
        if let Some(number) = self.0.get(code) {
            return *number;
        }
        let number = self.0.len() as u32;
        self.0.insert(code.to_vec(), number);
        number
    }
}

#[cfg(test)]
#[path = "tests/compute_codes.rs"]
mod tests;
