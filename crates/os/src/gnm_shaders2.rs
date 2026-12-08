//! libSceGnmDriver's shader-binding writers for the geometry stages and the update forms: `Es`,
//! `Gs`, `Hs`, `Ls`, the compute modifier form, and `sceGnmUpdateGsShader`/`sceGnmUpdateHsShader`.
//! Each validates its registers and writes the register sets that bind the stage, ending in a
//! filler; 0 on success, -1 when an argument is refused (nothing is written then). The update
//! forms carry the context registers in NOPs the driver applies.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:1747-1776` (es), `:1797-1823` (gs),
//! `:1825-1853` (hs), `:1855-1884` (ls), `:1593-1624` (cs with a modifier), `:2523-2552`
//! (update gs), `:2554-2586` (update hs).

use std::sync::Arc;

use crate::gnm_packets::{
    REFUSED, SET_CONTEXT_REGISTER, SET_SHADER_REGISTER, filler, read, set, update, write,
};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    type Writer = fn(&dyn Args) -> Result<Value, RegistryError>;
    let calls: [(&str, &str, Writer); 7] = [
        ("FUHG8sQ3R58", "sceGnmSetEsShader", es),
        ("UJwNuMBcUAk", "sceGnmSetGsShader", gs),
        ("VJNjFtqiF5w", "sceGnmSetHsShader", hs),
        ("vckdzbQ46SI", "sceGnmSetLsShader", ls),
        ("Kx-h-nWQJ8A", "sceGnmSetCsShaderWithModifier", cs),
        ("nLM2i2+65hA", "sceGnmUpdateGsShader", update_gs),
        ("GNlx+y7xPdE", "sceGnmUpdateHsShader", update_hs),
    ];
    for (nid, name, writer) in calls {
        registry.register_with_arity(LIBRARY, nid, name, 5, Arc::new(writer))?;
    }
    Ok(())
}

fn shader(args: &dyn Args, count: usize, minimum: u32) -> Option<(u64, Vec<u32>)> {
    let buffer = args.integer(0).unwrap_or(0);
    let size = args.integer(1).unwrap_or(0) as u32;
    let block = args.integer(2).unwrap_or(0);
    if buffer == 0 || size < minimum || block == 0 {
        return None;
    }
    let registers = read(args, block, count).ok()?;
    if registers[1] != 0 {
        return None;
    }
    Some((buffer, registers))
}

fn finish(args: &dyn Args, buffer: u64, mut words: Vec<u32>) -> Result<Value, RegistryError> {
    words.extend(filler(11));
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

fn es(args: &dyn Args) -> Result<Value, RegistryError> {
    let modifier = args.integer(3).unwrap_or(0) as u32;
    if modifier & 0xfcff_fc3f != 0 {
        return Ok(Value::Integer(REFUSED));
    }
    let Some((buffer, regs)) = shader(args, 4, 0x14) else {
        return Ok(Value::Integer(REFUSED));
    };
    let resource = if modifier == 0 {
        regs[2]
    } else {
        regs[2] & 0xfcff_fc3f | modifier
    };
    let mut words = set(SET_SHADER_REGISTER, 0xc8, &[regs[0], 0]);
    words.extend(set(SET_SHADER_REGISTER, 0xca, &[resource, regs[3]]));
    finish(args, buffer, words)
}

fn gs(args: &dyn Args) -> Result<Value, RegistryError> {
    let Some((buffer, regs)) = shader(args, 7, 0x1d) else {
        return Ok(Value::Integer(REFUSED));
    };
    let mut words = set(SET_SHADER_REGISTER, 0x88, &[regs[0], 0]);
    words.extend(set(SET_SHADER_REGISTER, 0x8a, &[regs[2], regs[3]]));
    words.extend(set(SET_CONTEXT_REGISTER, 0x2e5, &[regs[4]]));
    words.extend(set(SET_CONTEXT_REGISTER, 0x29b, &[regs[5]]));
    words.extend(set(SET_CONTEXT_REGISTER, 0x2e4, &[regs[6]]));
    finish(args, buffer, words)
}

fn hs(args: &dyn Args) -> Result<Value, RegistryError> {
    let param4 = args.integer(3).unwrap_or(0) as u32;
    let Some((buffer, regs)) = shader(args, 7, 0x1e) else {
        return Ok(Value::Integer(REFUSED));
    };
    let mut words = set(SET_SHADER_REGISTER, 0x108, &[regs[0], 0]);
    words.extend(set(SET_SHADER_REGISTER, 0x10a, &[regs[2], regs[3]]));
    words.extend(set(SET_CONTEXT_REGISTER, 0x286, &[regs[5], regs[6]]));
    words.extend(set(SET_CONTEXT_REGISTER, 0x2db, &[regs[4]]));
    words.extend(set(SET_CONTEXT_REGISTER, 0x2d6, &[param4]));
    finish(args, buffer, words)
}

fn ls(args: &dyn Args) -> Result<Value, RegistryError> {
    let modifier = args.integer(3).unwrap_or(0) as u32;
    let mask = if modifier & 0xffff_fc3f == 0 {
        0xffff_fc3f
    } else {
        0xfcff_fc3f
    };
    if modifier & mask != 0 {
        return Ok(Value::Integer(REFUSED));
    }
    let Some((buffer, regs)) = shader(args, 4, 0x17) else {
        return Ok(Value::Integer(REFUSED));
    };
    let resource = if modifier == 0 {
        regs[2]
    } else {
        regs[2] & mask | modifier
    };
    let mut words = set(SET_SHADER_REGISTER, 0x148, &[regs[0], 0]);
    words.extend(set(SET_SHADER_REGISTER, 0x14b, &[regs[3]]));
    words.extend(set(SET_SHADER_REGISTER, 0x14a, &[resource, regs[3]]));
    finish(args, buffer, words)
}

fn cs(args: &dyn Args) -> Result<Value, RegistryError> {
    let modifier = args.integer(3).unwrap_or(0) as u32;
    if modifier & 0xffff_fc3f != 0 {
        return Ok(Value::Integer(REFUSED));
    }
    let Some((buffer, regs)) = shader(args, 7, 0x19) else {
        return Ok(Value::Integer(REFUSED));
    };
    let resource = if modifier == 0 {
        regs[2]
    } else {
        regs[2] & 0xffff_fc3f | modifier
    };
    let mut words = set(SET_SHADER_REGISTER, 0x20c, &[regs[0], 0]);
    words.extend(set(SET_SHADER_REGISTER, 0x212, &[resource, regs[3]]));
    words.extend(set(
        SET_SHADER_REGISTER,
        0x207,
        &[regs[4], regs[5], regs[6]],
    ));
    finish(args, buffer, words)
}

fn update_gs(args: &dyn Args) -> Result<Value, RegistryError> {
    let Some((buffer, regs)) = shader(args, 7, 0x1d) else {
        return Ok(Value::Integer(REFUSED));
    };
    let mut words = set(SET_SHADER_REGISTER, 0x88, &[regs[0], 0]);
    words.extend(set(SET_SHADER_REGISTER, 0x8a, &[regs[2], regs[3]]));
    words.extend(update(0x2e5, &[regs[4]]));
    words.extend(update(0x29b, &[regs[5]]));
    words.extend(update(0x2e4, &[regs[6]]));
    finish(args, buffer, words)
}

fn update_hs(args: &dyn Args) -> Result<Value, RegistryError> {
    let config = args.integer(3).unwrap_or(0) as u32;
    let Some((buffer, regs)) = shader(args, 7, 0x1d) else {
        return Ok(Value::Integer(REFUSED));
    };
    let mut words = set(SET_SHADER_REGISTER, 0x108, &[regs[0], 0]);
    words.extend(set(SET_SHADER_REGISTER, 0x10a, &[regs[2], regs[3]]));
    words.extend(update(0x286, &[regs[5], regs[6]]));
    words.extend(update(0x2db, &[regs[4]]));
    words.extend(update(0x2d6, &[config]));
    finish(args, buffer, words)
}
