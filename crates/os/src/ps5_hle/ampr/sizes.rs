//! The record sizes the console's AMPR writers give their commands, and the ranges they accept.
//! reference-matched: rps5e `ps5hle/ampr/command_buffer.rs:47-230` (sizes from the console
//! library's measure functions).

/// The largest command memory `SetBuffer` accepts.
pub(super) const BUFFER_MOST: u64 = 64 << 20;
pub(super) const READ_FILE_OPCODE: u8 = 0x17;
const READ_MOST: u64 = 0x1_0000_0000;
const FILE_OFFSET_END: u64 = 0x100_0000_0000;
const APP_ADDRESS_END: u64 = 0xf000_0000_0000;

/// A read: 20 bytes, 24 with a file offset of 4 GiB or more.
pub(super) fn read_file(offset: u64) -> u64 {
    if offset >> 32 != 0 { 0x18 } else { 0x14 }
}

/// A read's destination and length: 1 byte to 4 GiB, inside the application's addresses.
pub(super) fn read_range(destination: u64, size: u64) -> bool {
    size != 0
        && size <= READ_MOST
        && destination <= APP_ADDRESS_END
        && APP_ADDRESS_END - destination >= size
}

pub(super) fn file_offset(offset: u64) -> bool {
    offset < FILE_OFFSET_END
}

/// WriteAddress: header and address; a value above 3 takes one more dword, one of 2^34 or
/// more two.
pub(super) fn write_address(value: u64) -> u64 {
    match value {
        v if v >> 34 != 0 => 0x10,
        v if v > 3 => 0x0c,
        _ => 0x08,
    }
}

/// WriteCounter of a 32-bit counter (the one form kept): a plain store of up to 0xfff is one
/// dword, a larger value two.
pub(super) fn write_counter(value: u32) -> u64 {
    if value <= 0xfff { 0x04 } else { 0x08 }
}

/// WaitOnCounter of a 32-bit counter without a mask: one dword for a value up to 0xff, two up
/// to 0xffff_ffff.
pub(super) fn wait_on_counter(value: u64) -> u64 {
    if value <= 0xff { 0x04 } else { 0x08 }
}
