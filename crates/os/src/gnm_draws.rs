//! libSceGnmDriver's draw writers: each writes one draw packet and a four-word filler into a
//! reservation of an exact size, and answers 0, or -1 when an argument is refused (nothing is
//! written then). On the base console the draw initiator's upper flag bits are not carried.
//!
//! `sceGnmDrawIndex(buffer, 10, count, indices, flags, type)`: an indexed draw from a buffer at
//! an even, non-null address. `sceGnmDrawIndexAuto(buffer, 7, count, flags)`: a draw with
//! generated indices. `sceGnmDrawIndexOffset(buffer, 9, offset, count, flags)`: an indexed draw
//! from an offset into the bound index buffer; flag bit 0 sets the packet's predicate.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:444-463`, `:465-477`, `:577-592`.

use std::sync::Arc;

use crate::gnm_packets::{REFUSED, filler, header, write};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
const DRAW_INDEX_2: u32 = 0x27;
const DRAW_INDEX_AUTO: u32 = 0x2d;
const DRAW_INDEX_OFFSET_2: u32 = 0x35;
/// Flag bits a draw may not carry (everything but the predicate and the upper three).
const FLAGS_REFUSED: u32 = 0x1fff_fffe;
/// The initiator of a draw whose indices the GPU generates.
const AUTO_INDEX: u32 = 2;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    type Writer = fn(&dyn Args) -> Result<Value, RegistryError>;
    let calls: [(&str, &str, usize, Writer); 3] = [
        ("HlTPoZ-oY7Y", "sceGnmDrawIndex", 6, indexed),
        ("GGsn7jMTxw4", "sceGnmDrawIndexAuto", 4, automatic),
        ("oYM+YzfCm2Y", "sceGnmDrawIndexOffset", 5, offset),
    ];
    for (nid, name, arity, writer) in calls {
        registry.register_with_arity(LIBRARY, nid, name, arity, Arc::new(writer))?;
    }
    Ok(())
}

fn finish(args: &dyn Args, buffer: u64, mut words: Vec<u32>) -> Result<Value, RegistryError> {
    words.extend(filler(4));
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

fn indexed(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, count) = (integer(0), integer(1) as u32, integer(2) as u32);
    let (indices, flags) = (integer(3), integer(4) as u32);
    if buffer == 0 || size != 10 || indices == 0 || indices & 1 != 0 || flags & FLAGS_REFUSED != 0 {
        return Ok(Value::Integer(REFUSED));
    }
    let (low, high) = (indices as u32, (indices >> 32) as u32);
    let words = vec![header(DRAW_INDEX_2, 5, 0), count, low, high, count, 0];
    finish(args, buffer, words)
}

fn automatic(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, count) = (integer(0), integer(1) as u32, integer(2) as u32);
    if buffer == 0 || size != 7 || integer(3) as u32 & FLAGS_REFUSED != 0 {
        return Ok(Value::Integer(REFUSED));
    }
    let words = vec![header(DRAW_INDEX_AUTO, 2, 0), count, AUTO_INDEX];
    finish(args, buffer, words)
}

fn offset(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, first) = (integer(0), integer(1) as u32, integer(2) as u32);
    let (count, flags) = (integer(3) as u32, integer(4) as u32);
    if buffer == 0 || size != 9 {
        return Ok(Value::Integer(REFUSED));
    }
    let head = header(DRAW_INDEX_OFFSET_2, 4, flags & 1);
    finish(args, buffer, vec![head, count, first, count, 0])
}
