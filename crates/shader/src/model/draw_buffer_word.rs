//! A constant buffer's words as the draw reads them: what `s_buffer_load_dword*` loads through
//! a V# of draw words, at an offset the draw knows (a T# in a bindless table, for one).

use super::{DrawValues, STEP, address};
use crate::constants::{BUFFER_DESCRIPTOR_DWORDS, BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT};
use crate::model::{Error, ValueId, ValueKind};

impl DrawValues<'_> {
    /// Dword `dword` of the buffer whose V# is at the draw words `buffer` names. A dword that
    /// doesn't end inside the record count (bytes, times the stride when there is one) reads
    /// 0: reference-matched, rps5e `ps5shader/src/interp/mod.rs:668-685`, its rows measured
    /// on hardware (`ps5shader/tests/hw_scalar_memory.rs`).
    pub(super) fn buffer_word(&mut self, buffer: ValueId, dword: u32) -> Result<u32, Error> {
        let program = self.program;
        let ValueKind::Buffer { descriptor } = &program.value(buffer)?.kind else {
            let text = format!(
                "value {} is a constant buffer whose V# isn't draw words",
                buffer.0
            );
            return Err(Error::InvalidIr(text));
        };
        let mut words = [0; BUFFER_DESCRIPTOR_DWORDS];
        for (index, word) in (0..).zip(&mut words) {
            let Some(path) = descriptor.offset(index) else {
                return Err(Error::InvalidIr(format!(
                    "no word {index} after {descriptor}"
                )));
            };
            *word = self.at(&path)?;
        }
        let [low, high, records, _] = words;
        let stride = high >> BUFFER_STRIDE_SHIFT & BUFFER_STRIDE_MASK;
        let limit = u64::from(records) * u64::from(stride.max(1));
        let bytes = u64::from(dword) * STEP;
        if bytes + STEP > limit {
            return Ok(0);
        }
        self.dword(address(self.high_mask, [low, high], bytes))
    }
}
