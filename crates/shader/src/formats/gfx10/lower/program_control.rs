//! Program-control rows gfx7 lowers differently: the branches on the debugger's conditional
//! bits, and messages with their fields.

use super::record;
use crate::constants::gfx10_opcodes::sopp as ownp;
use crate::constants::opcodes::sopp;
use crate::model::gfx10::{self, Encoding};
use crate::model::{Class, Control, Error, Instruction};

/// The branches on the debugger's conditional bits, which are clear outside a debugger: never
/// taken (rps5e `translate/mod.rs:973`, AnyPS5 `ScalarInstructions.cpp:491`).
const CONDITIONAL_DEBUG: [u16; 4] = [
    ownp::S_CBRANCH_CDBGSYS,
    ownp::S_CBRANCH_CDBGUSER,
    ownp::S_CBRANCH_CDBGSYS_OR_USER,
    ownp::S_CBRANCH_CDBGSYS_AND_USER,
];
/// Where `simm16` keeps a message's operation and stream.
const OPERATION_SHIFT: u16 = 4;
const STREAM_SHIFT: u16 = 8;

pub(super) fn never_taken(key: (Encoding, u16)) -> bool {
    key.0 == Encoding::Sopp && CONDITIONAL_DEBUG.contains(&key.1)
}

/// `s_sendmsg`, its id, operation and stream packed again as the ISA packs them in `simm16`
/// (the translator reads the message: `translate/mesh_output.rs`).
pub(super) fn message(instruction: &gfx10::Instruction) -> Option<Result<Instruction, Error>> {
    let gfx10::Control::Message {
        id,
        operation,
        stream,
    } = instruction.control
    else {
        return None;
    };
    let packed =
        u16::from(id) | u16::from(operation) << OPERATION_SHIFT | u16::from(stream) << STREAM_SHIFT;
    Some(
        record(instruction, Class::Sopp, sopp::S_SENDMSG).map(|mut lowered| {
            lowered.control = Control::Immediate(packed);
            lowered
        }),
    )
}
