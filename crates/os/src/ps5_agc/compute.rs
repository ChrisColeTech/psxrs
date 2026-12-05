//! The compute queue's (ACB) memory packets: a cache acquire, an event and a data write. Its
//! wait is in `waits`, its jumps, skips and rewinds in `control`, its dispatch in `indirect`.
//!
//! reference-matched, the same words in both: rps5e `agc/builders.rs:245-248,364-376,985-988`,
//! AnyPS5 `Acb/src/{Memory,Sync}.cpp` and `Command/src/Memory.cpp`.
//! - An acquire is the graphics queue's with engine 0 and no colour or depth operations.
//! - An event is always the two-word form; only the compute partial flush (7) has index 4.
//!   AnyPS5 refuses an event past `0x3f` and an address for the addressed events, which rps5e
//!   masks or drops: both stop by name.
//! - A data write takes the destination as it is (bits 8-11), and an address that is not
//!   aligned, which the queue refuses when it runs.

use super::acquire::{Acquire, acquire_packet};
use super::memory::{EVENT, byte, data_packet, stack};
use super::packets::{header, low, packet};
use super::{Row, refuse, value};
use crate::{Args, RegistryError};

const ACQUIRE_NAME: &str = "sceAgcAcbAcquireMem";
const EVENT_NAME: &str = "sceAgcAcbEventWrite";
const WRITE_NAME: &str = "sceAgcAcbWriteData";
/// The compute queue's partial flush, the one event with an index.
const PARTIAL_FLUSH: u32 = 7;

pub(super) const FUNCTIONS: [Row; 3] = [
    ("KT-hTp-Ch14", ACQUIRE_NAME, 5, acquire),
    ("cFazmnXpJOE", EVENT_NAME, 3, event),
    ("eZ4+17OQz4Q", WRITE_NAME, 8, write_data),
];

/// `(buffer, cache control, base, size, poll cycles)`.
fn acquire(args: &dyn Args) -> Result<u64, RegistryError> {
    let acquire = Acquire {
        engine: 0,
        operations: 0,
        cache: low(value(args, 1)),
        base: value(args, 2),
        size: value(args, 3),
        poll: low(value(args, 4)),
    };
    acquire_packet(args, &acquire, ACQUIRE_NAME)
}

/// `(buffer, event, address)`.
fn event(args: &dyn Args) -> Result<u64, RegistryError> {
    let (event, address) = (byte(value(args, 1)), value(args, 2));
    if event > 0x3f || (address != 0 && event & !1 == 0x38) {
        return Err(refuse(
            EVENT_NAME,
            format!("event {event:#x} at {address:#x}"),
        ));
    }
    let index = if event == PARTIAL_FLUSH { 0x400 } else { 0 };
    packet(args, &[header(EVENT, 2, 0), event | index])
}

/// `(buffer, destination, cache policy, address, data, words, increment, confirm)`.
fn write_data(args: &dyn Args) -> Result<u64, RegistryError> {
    let [destination, policy] = [1, 2].map(|index| byte(value(args, index)));
    let (address, data, count) = (value(args, 3), value(args, 4), low(value(args, 5)));
    let [increment, confirm] = [0, 1].map(|index| byte(stack(args, index)));
    if destination > 0xf
        || policy > 3
        || increment > 1
        || confirm > 1
        || (destination == 0 && confirm != 0)
        || data == 0
        || !(1..=0x3ffd).contains(&count)
    {
        let detail = format!(
            "destination {destination}, policy {policy}, {count} words from {data:#x} to \
             {address:#x}, increment {increment}, confirm {confirm}"
        );
        return Err(refuse(WRITE_NAME, detail));
    }
    let control = destination << 8 | increment << 16 | confirm << 20 | policy << 25;
    data_packet(args, control, address, data, count)
}
