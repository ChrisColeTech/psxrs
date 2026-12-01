//! `sceAgcCreateShader(object **created, object *header, const void *code)`: makes a shader
//! object usable where it is. Its pointers become absolute, the code's address is written into
//! it and into its program address registers, and `created` gets the object's address. The
//! code itself is only referred to; it is never written.
//!
//! The registers hold the program's offset from the code in units of 256 bytes (the low word,
//! then bits 0-7 of the next register), which becomes its address. A front half and a
//! function shader have none.
//!
//! reference-matched: rps5e `agc/shader.rs:97-217` (the order, the errors, and that an object
//! is created once) and AnyPS5 `Shader/src/{CreateShader,ShaderUtils}.cpp` (the same pointers,
//! registers and arithmetic). Where they differ:
//! - AnyPS5 stops on every error; rps5e returns the codes below, and they are used.
//! - A second create: AnyPS5 moves the program to the new code; rps5e refuses. Refused.
//! - Code that is not a 256-byte aligned 48-bit address: rps5e only logs it, though the
//!   registers cannot hold it. It stops by name here, as in AnyPS5, before anything is written.
//!   So does an unknown stage (AnyPS5 stops; rps5e treats it as having no registers).

use super::object::*;
use super::{INVALID_ARGUMENT, Row, refuse, value};
use crate::{Args, RegistryError};

const NAME: &str = "sceAgcCreateShader";
const BAD_MAGIC: u64 = 0x8a6c_0003;
const BAD_VERSION: u64 = 0x8a6c_0004;
const INCOMPLETE_REGISTERS: u64 = 0x8a6c_0005;
const ALREADY_CREATED: u64 = 0x8a6c_001f;
/// The bits a program's address must not have.
const UNADDRESSABLE: u64 = 0xffff_0000_0000_00ff;

const RELATIVE: [u64; 6] = [CONTEXT, SHADER, USER_DATA, SPECIALS, INPUTS, OUTPUTS];

pub(super) const FUNCTIONS: [Row; 1] = [("f3dg2CSgRKY", NAME, 3, create)];

/// The low program address register of a stage (shader registers): compute, pixel, geometry
/// (the ES one), hull (the LS one), two front halves, the geometry and hull back halves, and
/// the function shader. The high register follows it.
fn program_register(stage: u8) -> Result<Option<u32>, RegistryError> {
    Ok(match stage {
        0 => Some(0x20c),
        1 => Some(0x008),
        2 => Some(0x0c8),
        3 => Some(0x148),
        4 | 5 | 8 => None,
        6 => Some(0x088),
        7 => Some(0x108),
        other => return Err(refuse(NAME, format!("shader stage {other}"))),
    })
}

fn write_wide(args: &dyn Args, address: u64, value: u64) -> Result<(), RegistryError> {
    args.write_memory(address, &value.to_le_bytes())
}

/// Makes a pointer stored relative to its own field absolute; a null one stays null.
fn relocate(args: &dyn Args, field: u64) -> Result<(), RegistryError> {
    match wide(args, field)? {
        0 => Ok(()),
        relative => write_wide(args, field, field.wrapping_add(relative)),
    }
}

fn create(args: &dyn Args) -> Result<u64, RegistryError> {
    let (created, object, code) = (value(args, 0), value(args, 1), value(args, 2));
    if created == 0 || object == 0 || code == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    if word(args, object)? != MAGIC {
        return Ok(BAD_MAGIC);
    }
    if word(args, object + 4)? != VERSION {
        return Ok(BAD_VERSION);
    }
    if wide(args, object + CODE)? != 0 {
        return Ok(ALREADY_CREATED);
    }
    let program = program_register(stage(args, object)?)?;
    if code & UNADDRESSABLE != 0 {
        return Err(refuse(NAME, format!("code at {code:#x}")));
    }
    for field in RELATIVE {
        relocate(args, object + field)?;
    }
    write_wide(args, object + CODE, code)?;
    let user_data = wide(args, object + USER_DATA)?;
    if user_data != 0 {
        for index in 0..USER_DATA_POINTERS {
            relocate(args, user_data + index * 8)?;
        }
    }
    if let Some(low) = program
        && !set_program(args, object, code, low)?
    {
        return Ok(INCOMPLETE_REGISTERS);
    }
    write_wide(args, created, object)?;
    Ok(0)
}

/// Writes the program's address into its two registers; false when the table lacks them.
fn set_program(args: &dyn Args, object: u64, code: u64, low: u32) -> Result<bool, RegistryError> {
    let (table, registers) = shader_registers(args, object)?;
    let Some(at) = registers.iter().position(|pair| pair[0] == low) else {
        return Ok(false);
    };
    let Some(high) = registers.get(at + 1).filter(|pair| pair[0] == low + 1) else {
        return Ok(false);
    };
    let offset = u64::from(registers[at][1]) << 8 | u64::from(high[1] & 0xff) << 40;
    let address = code
        .checked_add(offset)
        .filter(|address| address & UNADDRESSABLE == 0)
        .ok_or_else(|| refuse(NAME, format!("program at {code:#x} + {offset:#x}")))?;
    let entry = table + at as u64 * 8;
    let low_value = (address >> 8) as u32;
    let high_value = (high[1] & 0xffff_ff00) | (address >> 40) as u32;
    args.write_memory(entry + 4, &low_value.to_le_bytes())?;
    args.write_memory(entry + 12, &high_value.to_le_bytes())?;
    Ok(true)
}
