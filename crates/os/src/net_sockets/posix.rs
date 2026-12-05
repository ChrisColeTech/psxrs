//! libScePosix's BSD socket calls over the same table: each answers its value, or -1 with the
//! thread's errno set. `socket`'s type may carry FreeBSD's `SOCK_CLOEXEC` (0x10000000; no
//! process is ever executed, so it changes nothing) and `SOCK_NONBLOCK` (0x20000000).
//! `close` of a socket descriptor is `ps5_posix_files.rs`'s, which asks this table first.

use std::sync::Arc;

use super::{Answer, Fail, Table, ops, options, select, transfer};
use crate::startup_time_zone::minus_one;
use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libScePosix";
const CLOEXEC: u64 = 0x1000_0000;
const NONBLOCK: u64 = 0x2000_0000;

type Call = fn(&dyn Args, &Table) -> Answer;

fn int(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn word(args: &dyn Args, index: usize) -> u64 {
    int(args, index) as u32 as u64
}

fn socket(args: &dyn Args, table: &Table) -> Answer {
    let kind = word(args, 1);
    let id = ops::socket(
        table,
        String::new(),
        word(args, 0),
        kind & !(CLOEXEC | NONBLOCK),
        word(args, 2),
    )?;
    if kind & NONBLOCK != 0 {
        let host = table.host(id, "socket")?;
        if let Err(code) = host.set_nonblocking(true) {
            let _ = ops::close(table, id);
            return Err(Fail::Errno(u64::from(code)));
        }
        if let Some(entry) = table.lock().get_mut(&(id as u32)) {
            entry.nonblocking = true;
        }
    }
    Ok(id)
}

const CALLS: &[(&str, &str, usize, Call)] = &[
    ("TU-d9PfIHPM", "socket", 3, socket),
    ("KuOmgKoqCdY", "bind", 3, |args, table| {
        ops::bind(args, table, word(args, 0), int(args, 1), word(args, 2))
    }),
    ("XVL8So3QJUk", "connect", 3, |args, table| {
        ops::connect(args, table, word(args, 0), int(args, 1), word(args, 2))
    }),
    ("RenI1lL1WFk", "getsockname", 3, |args, table| {
        ops::local_name(args, table, word(args, 0), int(args, 1), int(args, 2))
    }),
    ("6O8EwYOgH9Y", "getsockopt", 5, |args, table| {
        let option = [word(args, 1), word(args, 2), int(args, 3), int(args, 4)];
        options::get(args, table, word(args, 0), option)
    }),
    ("fFxGkxF2bVo", "setsockopt", 5, |args, table| {
        let option = [word(args, 1), word(args, 2), int(args, 3), word(args, 4)];
        options::set(args, table, word(args, 0), option)
    }),
    ("Ez8xjo9UF4E", "recv", 4, |args, table| {
        let data = (int(args, 1), int(args, 2), word(args, 3));
        transfer::receive(args, table, word(args, 0), data, None)
    }),
    ("lUk6wrGXyMw", "recvfrom", 6, |args, table| {
        let data = (int(args, 1), int(args, 2), word(args, 3));
        transfer::receive(
            args,
            table,
            word(args, 0),
            data,
            Some((int(args, 4), int(args, 5))),
        )
    }),
    ("oBr313PppNE", "sendto", 6, |args, table| {
        let data = (int(args, 1), int(args, 2), word(args, 3));
        transfer::send(
            args,
            table,
            word(args, 0),
            data,
            Some((int(args, 4), word(args, 5))),
        )
    }),
    ("T8fER+tIGgk", "select", 5, |args, table| {
        let sets = [int(args, 1), int(args, 2), int(args, 3)];
        select::select(args, table, word(args, 0), sets, int(args, 4))
    }),
    ("TUuiYS2kE8s", "shutdown", 2, |args, table| {
        ops::shutdown(table, word(args, 0), word(args, 1))
    }),
];

/// The module of the socket table's own close, which `ps5_posix_files.rs`'s `close` runs
/// first; no title imports it (a module name no console library has).
pub(crate) const INTERNAL: &str = "psxrs:sockets";
pub(crate) const CLOSE: &str = "close";

pub(super) fn register(registry: &mut Registry, table: &Table) -> Result<(), RegistryError> {
    let closing = table.clone();
    registry.register_with_arity(
        INTERNAL,
        CLOSE,
        "close (socket descriptors)",
        1,
        Arc::new(move |args| {
            let closed = ops::close(&closing, word(args, 0)).is_ok();
            Ok(Value::Integer(u64::from(closed)))
        }),
    )?;
    for &(nid, name, arity, call) in CALLS {
        let table = table.clone();
        registry.register_with_arity(
            LIB,
            nid,
            name,
            arity,
            Arc::new(move |args| match call(args, &table) {
                Ok(value) => Ok(Value::Integer(value)),
                Err(Fail::Errno(errno)) => minus_one(args, errno),
                Err(Fail::Stop(error)) => Err(error),
            }),
        )?;
    }
    Ok(())
}
