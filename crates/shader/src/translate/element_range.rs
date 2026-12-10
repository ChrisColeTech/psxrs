//! Whether a sub-dword element is inside its buffer. A dispatch binds a structured buffer to
//! the dword past its last element's first byte (`model/dispatch_bindings.rs`: GCN bounds it
//! by the element's index, so the last element's dword is read whole), so the binding's
//! length no longer stops an element past the V#'s range: it is tested here, by its first
//! byte against the V#'s bytes, `stride * records` with a stride, else `records` (Sea Islands
//! ISA, buffer range checking).

use crate::constants::{COMPARE_EQUAL, COMPARE_LESS};
use crate::model::{BinaryOp, Domain, Error, ValueId};
use crate::translate::Translator;
use crate::translate::built::Descriptor;

impl Translator<'_> {
    /// Whether the element at byte `bytes` of the V# `descriptor` names is inside it.
    pub(in crate::translate) fn element_inside(
        &mut self,
        descriptor: &Descriptor,
        bytes: ValueId,
    ) -> Result<ValueId, Error> {
        let records = match descriptor {
            Descriptor::Words(first) => {
                let location = first
                    .offset(2)
                    .ok_or_else(|| Error::InvalidIr(format!("no word 2 after {first}")))?;
                self.draw_value(location)?
            }
            Descriptor::Built(words) => words[2],
        };
        let stride = self.stride(descriptor)?;
        let structured = self.binary(BinaryOp::Multiply, stride, records)?;
        let zero = self.constant(0)?;
        let raw = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, stride, zero)?;
        let size = self.select(raw, records, structured)?;
        self.compare_values(Domain::Unsigned, COMPARE_LESS, bytes, size)
    }
}
