//! libSceGnmDriver's count-multi draw writers: an indexed or generated draw whose count the GPU
//! reads from a device address. Each validates its arguments and writes a three-word NOP, the
//! ten-word packet and a three-word filler into a 0x10-word reservation (the SDK's
//! `WriteNop<2>` on each side), answering 0, or -1 when an argument is
//! refused (nothing is written then).
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:537-570` (index indirect count multi),
//! `:649-680` (draw indirect count multi), `pm4_opcodes.h` (opcodes 0x9c, 0x9d).

use std::sync::Arc;

use crate::gnm_draws2::{
    DISPATCH_GRAPHICS_FLAGS, INDEX_STAGES, INDEXED_INDIRECT_ARGS, INDIRECT_ARGS, LIBRARY, sgpr,
};
use crate::gnm_packets::{REFUSED, filler, header, write};
use crate::{Args, Registry, RegistryError, Value};

const DRAW_INDIRECT_COUNT_MULTI: u32 = 0x9c;
const DRAW_INDEX_INDIRECT_COUNT_MULTI: u32 = 0x9d;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    type Writer = fn(&dyn Args) -> Result<Value, RegistryError>;
    let calls: [(&str, &str, Writer); 2] = [
        (
            "thbPcG7E7qk",
            "sceGnmDrawIndexIndirectCountMulti",
            index_indirect_count_multi,
        ),
        (
            "cUCo8OvArrw",
            "sceGnmDrawIndirectCountMulti",
            indirect_count_multi,
        ),
    ];
    for (nid, name, writer) in calls {
        registry.register_with_arity(LIBRARY, nid, name, 9, Arc::new(writer))?;
    }
    Ok(())
}

fn count_multi(args: &dyn Args, opcode: u32, indexed: bool) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, offset) = (integer(0), integer(1) as u32, integer(2) as u32);
    let max_count = integer(3) as u32;
    let count_addr = integer(4);
    let (stage, vertex, instance, flags) =
        (integer(5) as u32, integer(6), integer(7), integer(8) as u32);
    if buffer == 0 || size != 0x10 {
        return Ok(Value::Integer(REFUSED));
    }
    if indexed {
        if !INDEX_STAGES.contains(&stage) || vertex >= 0x10 || instance >= 0x10 {
            return Ok(Value::Integer(REFUSED));
        }
    } else if stage >= 7 || vertex >= 0x10 || instance >= 0x10 {
        return Ok(Value::Integer(REFUSED));
    }
    let initiator = if indexed {
        flags & DISPATCH_GRAPHICS_FLAGS
    } else {
        flags & DISPATCH_GRAPHICS_FLAGS | 2
    };
    // The leading NOP's last data word is written as zero, so the packet starts at word 3.
    let mut words = Vec::from(filler(3));
    words.push(0);
    words.push(header(opcode, 9, flags & 1));
    words.extend_from_slice(&[
        offset,
        sgpr(stage, vertex),
        sgpr(stage, instance),
        u32::from(count_addr != 0) << 0x1e,
        max_count,
        count_addr as u32,
        (count_addr >> 32) as u32,
        if indexed {
            INDEXED_INDIRECT_ARGS
        } else {
            INDIRECT_ARGS
        },
        initiator,
    ]);
    words.extend(filler(3));
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

fn index_indirect_count_multi(args: &dyn Args) -> Result<Value, RegistryError> {
    count_multi(args, DRAW_INDEX_INDIRECT_COUNT_MULTI, true)
}

fn indirect_count_multi(args: &dyn Args) -> Result<Value, RegistryError> {
    count_multi(args, DRAW_INDIRECT_COUNT_MULTI, false)
}
