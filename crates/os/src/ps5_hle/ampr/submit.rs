//! The libkernel APR submissions: `sceKernelAprSubmitCommandBuffer(object, priority)`,
//! `...AndGetId(object, priority, id*)`, `...AndGetResult(object, priority, result*, id*)` and
//! `sceKernelAprWaitCommandBuffer(id)`. A submission takes every command written so far; no
//! object, a priority above 6 or no command is EINVAL. An id is handed out only when asked for.
//! Errors are -1 with errno (the code's low 16 bits).
//! reference-matched: rps5e `ps5hle/ampr/mod.rs:1013-1047`, `engine.rs:260-289`.

use std::sync::Arc;

use super::buffer::Buffers;
use super::engine::{Engine, PRIORITIES};
use crate::startup_time_zone::minus_one;
use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;

pub(super) fn register(
    registry: &mut Registry,
    buffers: &Buffers,
    engine: &Engine,
) -> Result<(), RegistryError> {
    let forms = [
        (
            "eE4Szl8sil8",
            "sceKernelAprSubmitCommandBuffer",
            2,
            None,
            None,
        ),
        (
            "qvMUCyyaCSI",
            "sceKernelAprSubmitCommandBufferAndGetId",
            3,
            None,
            Some(2),
        ),
        (
            "ASoW5WE-UPo",
            "sceKernelAprSubmitCommandBufferAndGetResult",
            4,
            Some(2),
            Some(3),
        ),
    ];
    for (nid, name, arity, result, id) in forms {
        let (buffers, engine) = (buffers.clone(), engine.clone());
        let call = Arc::new(move |args: &dyn Args| {
            let at = |slot: Option<usize>| slot.map_or(0, |index| args.integer(index).unwrap_or(0));
            // The id form must have somewhere to put the id.
            let required = id.is_some() && result.is_none();
            let code = submit(args, (&buffers, &engine), (at(result), at(id)), required)?;
            answer(args, code)
        });
        registry.register_with_arity(LIBKERNEL, nid, name, arity, call)?;
    }
    let engine = engine.clone();
    registry.register_with_arity(
        LIBKERNEL,
        "rqwFKI4PAiM",
        "sceKernelAprWaitCommandBuffer",
        1,
        Arc::new(move |args| {
            let code = engine.wait(args.integer(0).unwrap_or(0) as u32)?;
            answer(args, code)
        }),
    )
}

fn answer(args: &dyn Args, code: u64) -> Result<Value, RegistryError> {
    match code {
        0 => Ok(Value::Integer(0)),
        code => minus_one(args, code & 0xffff),
    }
}

/// 0 or the error code.
fn submit(
    args: &dyn Args,
    (buffers, engine): (&Buffers, &Engine),
    (result, id_out): (u64, u64),
    id_required: bool,
) -> Result<u64, RegistryError> {
    let object = args.integer(0).unwrap_or(0);
    let priority = args.integer(1).unwrap_or(0) as u32 as usize;
    if object == 0 || priority >= PRIORITIES || (id_required && id_out == 0) {
        return Ok(INVALID);
    }
    let state = buffers.snapshot(args, object)?;
    if state.offset == 0 {
        return Ok(INVALID);
    }
    let commands: Vec<_> = state
        .commands
        .into_iter()
        .filter(|(at, _)| *at < state.offset)
        .collect();
    let id = match id_out {
        0 => 0,
        _ => engine.new_id()?,
    };
    if id_out != 0 {
        args.write_memory(id_out, &id.to_le_bytes())?;
    }
    engine.submit(priority, commands, (result, id))?;
    Ok(0)
}
