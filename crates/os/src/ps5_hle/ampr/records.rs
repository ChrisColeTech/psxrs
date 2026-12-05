//! The commands an AMPR buffer records: an APR read, an address write, a counter write and a
//! wait on a counter. Forms of the counter commands other than a plain 32-bit counter fail by
//! name. reference-matched: rps5e `ps5hle/ampr/mod.rs:200-230,330-450`.

use super::buffer::{Buffers, Command, DATA, read_u64};
use super::commands::{INVALID, LIBRARY, integer};
use super::engine::APP_COUNTERS;
use super::sizes;
use crate::{Args, RegistryError};

const BUSY: u64 = 0x8002_0010;
const DENIED: u64 = 0x8002_0001;

/// Records a command: EPERM without command memory, EBUSY when it doesn't fit.
pub(super) fn record(
    buffers: &Buffers,
    args: &dyn Args,
    (size, opcode): (u64, u8),
    command: Command,
) -> Result<u64, RegistryError> {
    let object = integer(args, 0);
    if read_u64(args, object + DATA)? == 0 {
        return Ok(DENIED);
    }
    match buffers.append(args, object, (size, opcode), Some(command))? {
        true => Ok(0),
        false => Ok(BUSY),
    }
}

/// `(object, -, -, fileId, destination, size, [stack] fileOffset)`.
pub(super) fn read_file(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let (file, destination, size) = (integer(args, 3) as u32, integer(args, 4), integer(args, 5));
    let offset = args.stack(0).unwrap_or(0);
    let range = sizes::read_range(destination, size) && sizes::file_offset(offset);
    if integer(args, 0) == 0 || !range {
        return Ok(INVALID);
    }
    let command = Command::ReadFile {
        file,
        destination,
        size,
        offset,
    };
    let opcode = sizes::READ_FILE_OPCODE;
    record(buffers, args, (sizes::read_file(offset), opcode), command)
}

/// `(object, address, value)`: an aligned u64 store at completion.
pub(super) fn write_address(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let (address, value) = (integer(args, 1), integer(args, 2));
    if integer(args, 0) == 0 || address == 0 || address & 7 != 0 {
        return Ok(INVALID);
    }
    let command = Command::WriteAddress { address, value };
    record(buffers, args, (sizes::write_address(value), 0), command)
}

/// `(object, uint8 index, uint8 access, value, uint8 operation, uint32 mode)`.
pub(super) fn write_counter(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let (index, access) = (integer(args, 1) as u8, integer(args, 2) as u8);
    let (value, operation) = (integer(args, 3), integer(args, 4) as u8);
    let mode = integer(args, 5) as u32;
    if integer(args, 0) == 0 || index >= APP_COUNTERS || access > 7 || operation > 4 || mode > 1 {
        return Ok(INVALID);
    }
    if access != 1 || operation != 0 || mode != 0 {
        let detail = format!("access {access}, operation {operation}, mode {mode}");
        return Err(RegistryError::new(LIBRARY, "WriteCounter form", detail));
    }
    let value = value as u32;
    let command = Command::WriteCounter { index, value };
    record(buffers, args, (sizes::write_counter(value), 0), command)
}

/// `(object, uint8 index, uint8 access, value, uint8 compare, uint8 maskOp, [stack] mask,
/// [stack] uint8 flush)`: waits on a shared counter.
pub(super) fn wait_on_counter(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let (index, access) = (integer(args, 1) as u8, integer(args, 2) as u8);
    let (value, compare) = (integer(args, 3), integer(args, 4) as u8);
    let (mask_op, flush) = (integer(args, 5) as u8, args.stack(1).unwrap_or(0) as u8);
    if integer(args, 0) == 0 || access > 7 || compare > 6 || mask_op > 1 || flush > 1 {
        return Ok(INVALID);
    }
    if access != 1 || mask_op != 0 || value > u64::from(u32::MAX) {
        let detail = format!("access {access}, mask operation {mask_op}, value {value:#x}");
        return Err(RegistryError::new(LIBRARY, "WaitOnCounter form", detail));
    }
    let command = Command::Wait {
        source: u64::from(index),
        value,
        compare,
        counter: true,
    };
    record(buffers, args, (sizes::wait_on_counter(value), 0), command)
}
