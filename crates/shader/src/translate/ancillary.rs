//! The pixel ancillary input (`SPI_PS_INPUT_ENA` bit 13): `layer << 16 | sample << 8 |
//! primitive class` (reference-matched: rps5e `ps5gpu/src/shader/io.rs` `pack_ancillary` and
//! the `Ancillary` system value; `ps5shader/src/resources/request.rs` for the class).
//!
//! Every field is a draw fact or follows from one: the class is the draw's primitives, the
//! sample is 0 unless the draw runs the program per sample, and the layer is 0 in a target of
//! one layer. Without a fact the input holds nothing a program may read, and a read says which
//! fact is missing.

use super::registers::Slot;
use crate::constants::ANCILLARY_CLASS_LAST;
use crate::model::{Input, ShaderRegisters, ValueKind};

/// What the ancillary input's register holds at entry.
pub(super) fn ancillary(registers: &ShaderRegisters) -> Slot {
    let missing = |what: &str| Slot::Missing(format!("the ancillary input needs {what}"));
    let Some(class) = registers.primitive_class else {
        return missing("the draw's primitive class");
    };
    let Some(class) = u8::try_from(class)
        .ok()
        .filter(|class| u32::from(*class) <= ANCILLARY_CLASS_LAST)
    else {
        return missing("a primitive class from 0 to 3");
    };
    match registers.per_sample {
        None => return missing("whether the draw runs the program per sample"),
        Some(true) => return missing("a rule for per-sample shading, which has none"),
        Some(false) => {}
    }
    match registers.target_layers {
        None => missing("the number of layers in the draw's target"),
        Some(1) => Slot::Entry(ValueKind::Constant(u32::from(class))),
        Some(_) => Slot::Entry(ValueKind::Input(Input::Ancillary { class })),
    }
}
