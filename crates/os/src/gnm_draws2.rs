//! libSceGnmDriver's indirect and multi draw writers: an indexed or generated draw whose
//! arguments the GPU reads from memory, and the multi/count forms. Each validates its arguments
//! and writes the packet plus a filler into a reservation of an exact size, answering 0, or -1
//! when an argument is refused (nothing is written then). On the base console the initiator's
//! upper flag bits are not carried.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:511-535` (draw index indirect),
//! `:537-570` (count multi), `:572-599` (index indirect multi), `:624-647` (draw indirect),
//! `:649-680` (draw indirect count multi), `:682-706` (indirect multi), `:601-622` and `:860-863`
//! (the stubbed `DrawIndexMultiInstanced` and `DrawOpaqueAuto` answer 0).

use std::sync::Arc;

use crate::gnm_packets::{REFUSED, filler, header, write};
use crate::{Args, Registry, RegistryError, Value};

pub(crate) const LIBRARY: &str = "libSceGnmDriver";
pub(crate) const DISPATCH_GRAPHICS_FLAGS: u32 = 0xe000_0000;
/// The SGPR offset of each shader stage for an indirect draw: Cs, Ps, Vs, Gs, Es, Hs, Ls.
const INDIRECT_SGPR_OFFSETS: [u32; 7] = [0, 0, 0x4c, 0, 0xcc, 0, 0x14c];
/// `sizeof(DrawIndexedIndirectArgs)` and `sizeof(DrawIndirectArgs)`, in bytes.
pub(crate) const INDEXED_INDIRECT_ARGS: u32 = 20;
pub(crate) const INDIRECT_ARGS: u32 = 16;
const DRAW_INDIRECT: u32 = 0x24;
const DRAW_INDEX_INDIRECT: u32 = 0x25;
const DRAW_INDIRECT_MULTI: u32 = 0x2c;
const DRAW_INDEX_INDIRECT_MULTI: u32 = 0x38;
/// The stages the index-indirect forms accept: Vs, Es, Ls.
pub(crate) const INDEX_STAGES: [u32; 3] = [2, 4, 6];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    type Writer = fn(&dyn Args) -> Result<Value, RegistryError>;
    let calls: [(&str, &str, usize, Writer); 5] = [
        ("ED9-Fjr8Ta4", "sceGnmDrawIndexIndirect", 7, index_indirect),
        (
            "5q95ravnueg",
            "sceGnmDrawIndexIndirectMulti",
            8,
            index_indirect_multi,
        ),
        ("4v+otIIdjqg", "sceGnmDrawIndirect", 7, indirect),
        ("f5QQLp9rzGk", "sceGnmDrawIndirectMulti", 8, indirect_multi),
        ("jHdPvIzlpKc", "sceGnmDrawIndexMultiInstanced", 0, stub),
    ];
    for (nid, name, arity, writer) in calls {
        registry.register_with_arity(LIBRARY, nid, name, arity, Arc::new(writer))?;
    }
    registry.register_with_arity(
        LIBRARY,
        "stDSYW2SBVM",
        "sceGnmDrawOpaqueAuto",
        0,
        Arc::new(stub),
    )?;
    crate::gnm_draws3::register(registry)
}

fn stub(_: &dyn Args) -> Result<Value, RegistryError> {
    Ok(Value::Integer(0))
}

/// The value an indirect draw writes into its SGPR-offset word: the stage's base, unless the
/// argument is 0 (then 0).
pub(crate) fn sgpr(stage: u32, offset: u64) -> u32 {
    if offset == 0 {
        0
    } else {
        (offset as u32 & 0xffff) + INDIRECT_SGPR_OFFSETS[stage as usize]
    }
}

fn index_indirect(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, offset) = (integer(0), integer(1) as u32, integer(2) as u32);
    let (stage, vertex, instance, flags) =
        (integer(3) as u32, integer(4), integer(5), integer(6) as u32);
    if buffer == 0 || size != 9 || stage >= 7 || vertex >= 0x10 || instance >= 0x10 {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words = vec![header(DRAW_INDEX_INDIRECT, 4, flags & 1)];
    words.extend_from_slice(&[
        offset,
        sgpr(stage, vertex),
        sgpr(stage, instance),
        flags & DISPATCH_GRAPHICS_FLAGS,
    ]);
    finish(args, buffer, words)
}

fn indirect(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, offset) = (integer(0), integer(1) as u32, integer(2) as u32);
    let (stage, vertex, instance, flags) =
        (integer(3) as u32, integer(4), integer(5), integer(6) as u32);
    if buffer == 0 || size != 9 || stage >= 7 || vertex >= 0x10 || instance >= 0x10 {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words = vec![header(DRAW_INDIRECT, 4, flags & 1)];
    words.extend_from_slice(&[
        offset,
        sgpr(stage, vertex),
        sgpr(stage, instance),
        flags & DISPATCH_GRAPHICS_FLAGS | 2,
    ]);
    finish(args, buffer, words)
}

fn index_indirect_multi(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, offset, max_count) = (
        integer(0),
        integer(1) as u32,
        integer(2) as u32,
        integer(3) as u32,
    );
    let (stage, vertex, instance, flags) =
        (integer(4) as u32, integer(5), integer(6), integer(7) as u32);
    if buffer == 0
        || size != 11
        || !INDEX_STAGES.contains(&stage)
        || vertex >= 0x10
        || instance >= 0x10
    {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words = vec![header(DRAW_INDEX_INDIRECT_MULTI, 6, flags & 1)];
    words.extend_from_slice(&[
        offset,
        sgpr(stage, vertex),
        sgpr(stage, instance),
        max_count,
        INDEXED_INDIRECT_ARGS,
        flags & DISPATCH_GRAPHICS_FLAGS,
    ]);
    finish(args, buffer, words)
}

fn indirect_multi(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, offset, max_count) = (
        integer(0),
        integer(1) as u32,
        integer(2) as u32,
        integer(3) as u32,
    );
    let (stage, vertex, instance, flags) =
        (integer(4) as u32, integer(5), integer(6), integer(7) as u32);
    if buffer == 0 || size != 11 || stage >= 7 || vertex >= 0x10 || instance >= 0x10 {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words = vec![header(DRAW_INDIRECT_MULTI, 6, flags & 1)];
    words.extend_from_slice(&[
        offset,
        sgpr(stage, vertex),
        sgpr(stage, instance),
        max_count,
        INDIRECT_ARGS,
        flags & DISPATCH_GRAPHICS_FLAGS | 2,
    ]);
    finish(args, buffer, words)
}

fn finish(args: &dyn Args, buffer: u64, mut words: Vec<u32>) -> Result<Value, RegistryError> {
    words.extend(filler(3));
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}
