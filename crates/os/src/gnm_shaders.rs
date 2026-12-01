//! libSceGnmDriver's shader-binding writers for the vertex and pixel stages. Each takes a
//! reservation in the title's command buffer and the stage's register block (the words the
//! shader compiler stored beside the program) and writes the register sets that bind it, ending
//! in a filler; 0 on success, -1 when an argument is refused (nothing is written then).
//!
//! `sceGnmSetVsShader(buffer, words, registers, modifier)` needs 0x1d words; the modifier
//! replaces the masked bits of the second resource word. `sceGnmSetPsShader350(buffer, words,
//! registers)` needs 0x28 words; null registers unbind the pixel shader. The `Update` forms
//! write the same shader registers but carry the context registers in NOPs the driver applies.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:1690-1726` (pixel), `:1788-1817`
//! (vertex), `:2422-2465` and `:2467-2500` (the update forms).

use std::sync::Arc;

use crate::gnm_packets::{
    REFUSED, SET_CONTEXT_REGISTER, SET_SHADER_REGISTER, filler, read, set, update, write,
};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
/// The bits of the vertex stage's first resource word a modifier may not touch.
const VERTEX_MODIFIER_KEPT: u32 = 0xfcff_fc3f;
/// (context register, index into the stage's register block, count).
const VERTEX_CONTEXT: [(u32, usize, usize); 3] = [(0x207, 6, 1), (0x1b1, 4, 1), (0x1c3, 5, 1)];
const PIXEL_CONTEXT: [(u32, usize, usize); 6] = [
    (0x1c4, 4, 2),
    (0x1b3, 6, 2),
    (0x1b6, 8, 1),
    (0x1b8, 9, 1),
    (0x203, 10, 1),
    (0x8f, 11, 1),
];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    type Writer = fn(&dyn Args, bool) -> Result<Value, RegistryError>;
    let calls: [(&str, &str, usize, Writer, bool); 4] = [
        ("gAhCn6UiU4Y", "sceGnmSetVsShader", 4, vertex, false),
        ("V31V01UiScY", "sceGnmUpdateVsShader", 4, vertex, true),
        ("5uFKckiJYRM", "sceGnmSetPsShader350", 3, pixel, false),
        ("mLVL7N7BVBg", "sceGnmUpdatePsShader350", 3, pixel, true),
    ];
    for (nid, name, arity, writer, deferred) in calls {
        let function = Arc::new(move |args: &dyn Args| writer(args, deferred));
        registry.register_with_arity(LIBRARY, nid, name, arity, function)?;
    }
    Ok(())
}

fn context(deferred: bool, offset: u32, values: &[u32]) -> Vec<u32> {
    if deferred {
        update(offset, values)
    } else {
        set(SET_CONTEXT_REGISTER, offset, values)
    }
}

fn vertex(args: &dyn Args, deferred: bool) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, block) = (integer(0), integer(1) as u32, integer(2));
    let modifier = integer(3) as u32;
    if buffer == 0 || size <= 0x1c || block == 0 || modifier & VERTEX_MODIFIER_KEPT != 0 {
        return Ok(Value::Integer(REFUSED));
    }
    let registers = read(args, block, 7)?;
    if registers[1] != 0 {
        return Ok(Value::Integer(REFUSED));
    }
    let resource = match modifier {
        0 => registers[2],
        _ => registers[2] & VERTEX_MODIFIER_KEPT | modifier,
    };
    let mut words = set(SET_SHADER_REGISTER, 0x48, &[registers[0], 0]);
    words.extend(set(SET_SHADER_REGISTER, 0x4a, &[resource, registers[3]]));
    for (offset, index, count) in VERTEX_CONTEXT {
        words.extend(context(deferred, offset, &registers[index..index + count]));
    }
    words.extend(filler(12));
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

fn pixel(args: &dyn Args, deferred: bool) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size, block) = (integer(0), integer(1) as u32, integer(2));
    if buffer == 0 || size <= 0x27 {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words;
    if block == 0 {
        words = set(SET_SHADER_REGISTER, 8, &[0, 0]);
        words.extend(context(deferred, 0x203, &[0]));
        words.extend(set(SET_CONTEXT_REGISTER, 0x8f, &[0xf]));
        words.extend(filler(0x1e));
    } else {
        let registers = read(args, block, 12)?;
        if registers[1] != 0 {
            return Ok(Value::Integer(REFUSED));
        }
        words = set(SET_SHADER_REGISTER, 8, &[registers[0], 0]);
        words.extend(set(SET_SHADER_REGISTER, 10, &registers[2..4]));
        for (offset, index, count) in PIXEL_CONTEXT {
            words.extend(context(deferred, offset, &registers[index..index + count]));
        }
        words.extend(filler(12));
    }
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}
