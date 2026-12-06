//! Which buffer updates of a dispatch may meet (`dispatch_updates.rs`).
//!
//! Updates of one kind through one binding may meet: no order changes the outcome, and a
//! `glc` result is that of one order, as on the console. Updates of two kinds (an add and a
//! minimum) give different outcomes in different orders, and one wave's two instructions are
//! ordered on the console but not between two invocations here, so two such updates must be
//! shown never to reach the same dword: at two different dwords every thread names alike, or
//! at fields of a record that differ in every record (one stride, offsets apart in it), or
//! at a dword no record's field is at.

use super::TexelAtomic;
use crate::constants::DWORD_BYTES;

const DWORD: u32 = DWORD_BYTES as u32;

/// Where an update's dwords may be.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum At {
    /// Byte `0`, the same for every thread.
    Byte(u32),
    /// Byte `inside` of some record of `stride` bytes.
    Field {
        stride: u32,
        inside: u32,
    },
    Anywhere,
}

/// A buffer update's kind and where it may be.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Kind {
    pub op: TexelAtomic,
    pub at: At,
}

/// Whether the dword at `byte` is never a field at `inside` of a record of `stride`.
fn off_the_field(byte: u32, stride: u32, inside: u32) -> bool {
    let whole = [byte, stride, inside]
        .iter()
        .all(|it| it.is_multiple_of(DWORD));
    whole && stride > 0 && byte % stride != inside % stride
}

impl Kind {
    /// Whether two updates may be through one binding (the module's doc).
    pub fn can_share(self, other: Self) -> bool {
        let apart = match (self.at, other.at) {
            (At::Byte(first), At::Byte(second)) => first / DWORD != second / DWORD,
            (At::Byte(byte), At::Field { stride, inside })
            | (At::Field { stride, inside }, At::Byte(byte)) => off_the_field(byte, stride, inside),
            (
                At::Field { stride, inside },
                At::Field {
                    stride: other,
                    inside: second,
                },
            ) => stride == other && off_the_field(inside, stride, second),
            _ => false,
        };
        self.op == other.op || apart
    }
}
