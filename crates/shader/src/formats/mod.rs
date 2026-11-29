mod gfx10;
mod gfx7;

use crate::constants::DWORD_BYTES;
use crate::model::{Error, Generation, Operation, Program, ValueKind, ValueType};

pub(crate) use gfx7::decode as decode_gfx7;
pub(crate) use gfx10::decode as decode_gfx10;

fn word(code: &[u8], offset: usize, generation: Generation) -> Result<u32, Error> {
    let bytes = code
        .get(offset..offset + DWORD_BYTES)
        .ok_or_else(|| Error::decode(generation, offset, "instruction", "truncated dword"))?;
    let array = <[u8; DWORD_BYTES]>::try_from(bytes)
        .map_err(|_| Error::decode(generation, offset, "instruction", "truncated dword"))?;
    Ok(u32::from_le_bytes(array))
}

fn emit_slice() -> Result<Program, Error> {
    let mut program = Program::default();
    let invocation = program.add_value(ValueType::U32, ValueKind::InvocationId)?;
    let shift = program.add_value(ValueType::U32, ValueKind::Constant(2))?;
    let byte_offset = program.add_value(
        ValueType::U32,
        ValueKind::ShiftLeft {
            value: invocation,
            shift,
        },
    )?;
    let resource = program.add_value(ValueType::Buffer, ValueKind::UserBuffer { sgpr_base: 0 })?;
    program.block.push(Operation::StoreDword {
        resource,
        byte_offset,
        value: invocation,
    });
    program.block.push(Operation::End);
    Ok(program)
}

fn reject_trailing(code: &[u8], offset: usize, generation: Generation) -> Result<(), Error> {
    if code.len() == offset {
        Ok(())
    } else {
        Err(Error::decode(
            generation,
            offset,
            "padding",
            format!("unexpected {} trailing bytes", code.len() - offset),
        ))
    }
}
