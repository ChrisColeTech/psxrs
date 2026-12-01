//! Register writes: the tables of `(register, value)` pairs a packet refers to (indirect), the
//! patches of those packets, and a run of shader registers inside a packet (direct).
//!
//! reference-matched: rps5e `agc/builders.rs` (`set_registers_indirect`, `set_register_range`)
//! and `agc/patch.rs` (`indirect_*`), AnyPS5 `Command/src/Packet.cpp`
//! (`WriteIndirectRegisters`, `PatchIndirect*`), `Cb/src/Registers.cpp`. A wrong packet is
//! rps5e's error code; AnyPS5 stops. Where they differ on arguments the packet cannot hold, the
//! call stops by name.

use super::object::word;
use super::packets::{allocate, bytes, header, high, low, packet};
use super::{Row, refuse, value};
use crate::gnm_packets::{read, write};
use crate::{Args, RegistryError};

pub(super) const INVALID_PACKET: u64 = 0x8a6c_000c;
const SHADER: u32 = 0x63;
const UCONFIG: u32 = 0x64;
const CONTEXT: u32 = 0x9f;
const SET_SHADER: u32 = 0x76;
const TABLE_WORDS: u32 = 5;
const TABLE_LIMIT: u32 = 0x3fff;
/// The most values in one direct write: the packet also has its header and register.
const RANGE_LIMIT: u32 = 0x3ffe;

const TABLE_CONTEXT: &str = "sceAgcDcbSetCxRegistersIndirect";
const TABLE_SHADER: &str = "sceAgcDcbSetShRegistersIndirect";
const TABLE_UCONFIG: &str = "sceAgcDcbSetUcRegistersIndirect";
const SET_SHADER_ADDRESS: &str = "sceAgcSetShRegIndirectPatchSetAddress";
const ADD_SHADER: &str = "sceAgcSetShRegIndirectPatchAddRegisters";
const SET_CONTEXT_ADDRESS: &str = "sceAgcSetCxRegIndirectPatchSetAddress";
const SET_UCONFIG_ADDRESS: &str = "sceAgcSetUcRegIndirectPatchSetAddress";
const ADD_CONTEXT: &str = "sceAgcSetCxRegIndirectPatchAddRegisters";
const ADD_UCONFIG: &str = "sceAgcSetUcRegIndirectPatchAddRegisters";
const RANGE: &str = "sceAgcCbSetShRegisterRangeDirect";
const RANGE_SIZE: &str = "sceAgcCbSetShRegisterRangeDirectGetSize";

pub(super) const FUNCTIONS: [Row; 11] = [
    ("ZvwO9euwYzc", TABLE_CONTEXT, 3, |args| {
        table(args, CONTEXT, TABLE_CONTEXT)
    }),
    ("-HOOCn0JY48", TABLE_SHADER, 3, |args| {
        table(args, SHADER, TABLE_SHADER)
    }),
    ("hvUfkUIQcOE", TABLE_UCONFIG, 3, |args| {
        table(args, UCONFIG, TABLE_UCONFIG)
    }),
    ("vcmNN+AAXnY", SET_CONTEXT_ADDRESS, 2, |args| {
        set_address(args, CONTEXT, SET_CONTEXT_ADDRESS)
    }),
    ("6lNcCp+fxi4", SET_UCONFIG_ADDRESS, 2, |args| {
        set_address(args, UCONFIG, SET_UCONFIG_ADDRESS)
    }),
    ("Qrj4c+61z4A", SET_SHADER_ADDRESS, 2, |args| {
        set_address(args, SHADER, SET_SHADER_ADDRESS)
    }),
    ("z2duB-hHQSM", ADD_SHADER, 2, |args| {
        add_registers(args, SHADER, ADD_SHADER)
    }),
    ("d-6uF9sZDIU", ADD_CONTEXT, 2, |args| {
        add_registers(args, CONTEXT, ADD_CONTEXT)
    }),
    ("vRoArM9zaIk", ADD_UCONFIG, 2, |args| {
        add_registers(args, UCONFIG, ADD_UCONFIG)
    }),
    ("n2fD4A+pb+g", RANGE, 4, range),
    ("bxGoVxpdSPQ", RANGE_SIZE, 1, |args| {
        bytes((value(args, 0) as u32).wrapping_add(2))
    }),
];

/// `(buffer, pairs, count)`: the packet that loads `count` pairs when the GPU reaches it.
fn table(args: &dyn Args, opcode: u32, name: &'static str) -> Result<u64, RegistryError> {
    let (pairs, count) = (value(args, 1), value(args, 2) as u32);
    if count > TABLE_LIMIT || (pairs == 0 && count != 0) || pairs & 3 != 0 {
        return Err(refuse(name, format!("{count} registers at {pairs:#x}")));
    }
    let first = header(opcode, TABLE_WORDS, 0);
    packet(args, &[first, low(pairs), high(pairs), 0x8000_0000, count])
}

/// Whether `address` holds a packet of `opcode` (only the opcode is looked at).
pub(super) fn is_packet(args: &dyn Args, address: u64, opcode: u32) -> Result<bool, RegistryError> {
    Ok(address != 0 && word(args, address)? >> 8 & 0xff == opcode)
}

/// `(packet, pairs)`: where a table packet's pairs are.
fn set_address(args: &dyn Args, opcode: u32, name: &'static str) -> Result<u64, RegistryError> {
    let (at, pairs) = (value(args, 0), value(args, 1));
    if !is_packet(args, at, opcode)? {
        return Ok(INVALID_PACKET);
    }
    if pairs == 0 || pairs & 3 != 0 {
        return Err(refuse(name, format!("registers at {pairs:#x}")));
    }
    write(args, at + 4, &[low(pairs), high(pairs)])?;
    Ok(0)
}

/// `(packet, count)`: adds to a table packet's count.
fn add_registers(args: &dyn Args, opcode: u32, name: &'static str) -> Result<u64, RegistryError> {
    let (at, added) = (value(args, 0), value(args, 1) as u32);
    if !is_packet(args, at, opcode)? {
        return Ok(INVALID_PACKET);
    }
    let count = word(args, at + 16)?;
    let total = count.checked_add(added).filter(|all| *all <= TABLE_LIMIT);
    let total = total.ok_or_else(|| refuse(name, format!("{count} + {added} registers")))?;
    write(args, at + 16, &[total])?;
    Ok(0)
}

/// `(buffer, register, values, count)`: a run of shader registers. Without `values` the caller
/// writes them into the packet.
fn range(args: &dyn Args) -> Result<u64, RegistryError> {
    let (register, values) = (value(args, 1) as u32, value(args, 2));
    let count = value(args, 3) as u32;
    if count > RANGE_LIMIT || register > 0xffff || register + count > 0x1_0000 {
        return Err(refuse(RANGE, format!("{count} registers at {register:#x}")));
    }
    let mut words = vec![header(SET_SHADER, count + 2, 0), register];
    if values != 0 {
        words.extend(read(args, values, count as usize)?);
    }
    let Some(at) = allocate(args, value(args, 0), count + 2)? else {
        return Ok(0);
    };
    write(args, at, &words)?;
    Ok(at)
}
