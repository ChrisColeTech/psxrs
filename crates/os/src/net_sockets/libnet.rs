//! libSceNet's socket calls: each answers its value, or `SCE_NET_ERROR_*` with the thread's
//! libSceNet errno stored (`errno_slots.rs`); `sceNetErrnoLoc` answers that slot.

use std::sync::Arc;

use super::errno_slots::Slots;
use super::{Answer, Table, info, ops, resolver, transfer};
use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceNet";
/// A socket's name is at most 31 bytes and a NUL (`SceNetSockInfo.name[32]`).
const NAME_BYTES: u64 = 32;

type Call = fn(&dyn Args, &Table) -> Answer;

const CALLS: &[(&str, &str, usize, Call)] = &[
    ("Q4qBuN-c0ZM", "sceNetSocket", 4, |args, table| {
        let name = resolver::read_text(args, int(args, 0), NAME_BYTES);
        let field = |index| int(args, index) as u32 as u64;
        ops::socket(table, name, field(1), field(2), field(3))
    }),
    ("45ggEzakPJQ", "sceNetSocketClose", 1, |args, table| {
        ops::close(table, id(args))
    }),
    ("bErx49PgxyY", "sceNetBind", 3, |args, table| {
        let length = int(args, 2) as u32 as u64;
        ops::bind(args, table, id(args), int(args, 1), length)
    }),
    ("TSM6whtekok", "sceNetShutdown", 2, |args, table| {
        ops::shutdown(table, id(args), int(args, 1) as u32 as u64)
    }),
    ("9wO9XrMsNhc", "sceNetRecv", 4, |args, table| {
        let data = (int(args, 1), int(args, 2), int(args, 3) as u32 as u64);
        transfer::receive(args, table, id(args), data, None)
    }),
    ("beRjXBn-z+o", "sceNetSend", 4, |args, table| {
        let data = (int(args, 1), int(args, 2), int(args, 3) as u32 as u64);
        transfer::send(args, table, id(args), data, None)
    }),
    ("hLuXdjHnhiI", "sceNetGetSockInfo", 4, |args, table| {
        let socket = int(args, 0) as u32 as i32;
        info::sock_info(
            args,
            table,
            socket,
            int(args, 1),
            [int(args, 2), int(args, 3)],
        )
    }),
];

fn int(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn id(args: &dyn Args) -> u64 {
    int(args, 0) as u32 as u64
}

pub(super) fn register(
    registry: &mut Registry,
    table: &Table,
    slots: &Slots,
) -> Result<(), RegistryError> {
    for &(nid, name, arity, call) in CALLS {
        let (table, slots) = (table.clone(), slots.clone());
        registry.register_with_arity(
            LIB,
            nid,
            name,
            arity,
            Arc::new(move |args| slots.answer(args, call(args, &table))),
        )?;
    }
    let slots = slots.clone();
    registry.register_with_arity(
        LIB,
        "HQOwnfMGipQ",
        "sceNetErrnoLoc",
        0,
        Arc::new(move |args| Ok(Value::Integer(slots.address(args)?))),
    )
}
