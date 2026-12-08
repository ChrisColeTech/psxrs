//! libSceGnmDriver's compute dispatch writers and mip-stats reports: `sceGnmDispatchDirect`,
//! `sceGnmDispatchIndirect` (a compute-typed dispatch directly or from an argument buffer),
//! `sceGnmDispatchIndirectOnMec` (the two raw packets the MEC reads), and the mip-stats setup.
//! Each validates its arguments and writes the packet plus a filler, answering 0, or -1 when an
//! argument is refused (nothing is written then).
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:397-412` (direct), `:414-428`
//! (indirect), `:430-440` (on mec), `:1987-2006` (mip stats), `:392-395` and `:1496-1499`
//! (the stubbed disable/request answer 0), `pm4_opcodes.h` (opcodes 0x15, 0x16).

use std::sync::Arc;

use crate::gnm_packets::{REFUSED, filler, header, write};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
const DISPATCH_DIRECT: u32 = 0x15;
const DISPATCH_INDIRECT: u32 = 0x16;
/// The compute shader-type bit a dispatch header carries.
const COMPUTE: u32 = 2;
/// The ordered-append initiator bits.
const ORDERED_APPEND: u32 = 0x18;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    type Writer = fn(&dyn Args) -> Result<Value, RegistryError>;
    let calls: [(&str, &str, usize, Writer); 6] = [
        ("0BzLGljcwBo", "sceGnmDispatchDirect", 6, direct),
        ("Z43vKp5k7r0", "sceGnmDispatchIndirect", 4, indirect),
        ("wED4ZXCFJT0", "sceGnmDispatchIndirectOnMec", 4, on_mec),
        (
            "+xuDhxlWRPg",
            "sceGnmSetupMipStatsReport",
            5,
            setup_mip_stats,
        ),
        (
            "f85orjx7qts",
            "sceGnmRequestMipStatsReportAndReset",
            0,
            zero,
        ),
        ("HHo1BAljZO8", "sceGnmDisableMipStatsReport", 0, zero),
    ];
    for (nid, name, arity, writer) in calls {
        registry.register_with_arity(LIBRARY, nid, name, arity, Arc::new(writer))?;
    }
    Ok(())
}

fn zero(_: &dyn Args) -> Result<Value, RegistryError> {
    Ok(Value::Integer(0))
}

fn direct(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size) = (integer(0), integer(1) as u32);
    let (x, y, z, flags) = (
        integer(2) as u32,
        integer(3) as u32,
        integer(4) as u32,
        integer(5) as u32,
    );
    if buffer == 0 || size != 9 || (x | y | z) as i32 <= -1 {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words = vec![header(DISPATCH_DIRECT, 4, flags & 1 | COMPUTE)];
    words.extend_from_slice(&[x, y, z, flags & ORDERED_APPEND | 1]);
    words.extend(filler(3));
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

fn indirect(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, offset, flags) = (
        integer(0),
        integer(1) as u32,
        integer(2) as u32,
        integer(3) as u32,
    );
    if buffer == 0 || size != 7 {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words = vec![header(DISPATCH_INDIRECT, 2, flags & 1 | COMPUTE)];
    words.extend_from_slice(&[offset, flags & ORDERED_APPEND | 1]);
    words.extend(filler(3));
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

fn on_mec(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, arguments, modifier) =
        (integer(0), integer(1) as u32, integer(2), integer(3) as u32);
    if buffer == 0 || size != 8 || arguments == 0 || !arguments.is_multiple_of(4) {
        return Ok(Value::Integer(REFUSED));
    }
    let words = vec![
        0xc002_1602 | (modifier & 1),
        arguments as u32,
        (arguments >> 32) as u32,
        modifier & ORDERED_APPEND | 1,
        0xc002_1000,
        0,
    ];
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

/// `sceGnmSetupMipStatsReport(output, size, intervals, reports, force)`: the output must be
/// non-null and its address must have bits 0-5 and 32-55 clear; the size must be at least 0x1040
/// and leave 0x40 bytes below a 0x800 boundary. The buffer is zeroed with a 0x40 marker first.
fn setup_mip_stats(args: &dyn Args) -> Result<Value, RegistryError> {
    let output = args.integer(0).unwrap_or(0);
    let size = args.integer(1).unwrap_or(0) as u32;
    if output == 0 || output & 0xffff_ff00_0000_003f != 0 {
        return Ok(Value::Integer(0x8000_0001));
    }
    if size < 0x1040 || size & 0x7ff != 0x40 {
        return Ok(Value::Integer(0x8000_0002));
    }
    let mut first = vec![0u8; 0x40];
    first[..4].copy_from_slice(&0x40u32.to_le_bytes());
    args.write_memory(output, &first)?;
    let rest = vec![0u8; (size as usize) - 0x40];
    args.write_memory(output + 0x40, &rest)?;
    Ok(Value::Integer(0))
}
