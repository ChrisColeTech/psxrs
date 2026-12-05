//! libSceNet's resolver and address helpers on a console with no network connected: a
//! resolver is an object made over a live memory pool; a dotted IPv4 literal resolves, and a
//! name answers "no DNS server" (there is none without a connection, and `sceNetCtlGetState`
//! says disconnected). The MAC address reads as zeros: no adapter is up.
//! reference-matched: rps5e `ps5hle/net.rs:1644-1740` (resolver ids 0-31, the argument checks
//! and their order, a one-second minimum time-out with 0 meaning one second, flags 0x1 and
//! 0x10000, `RESOLVER_ENOSPACE` 0x804101de, `RESOLVER_NO_DNS` 0x804101e1), `:787-799` (the MAC
//! address), `:1839-1860` (`sceNetInetPton`: 1 parsed, 0 not, the family and null checks).

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, Mutex};

use super::errno_slots::Slots;
use super::{AF_INET, AF_INET6, Answer, EBADF, EFAULT, EINVAL, Fail};
use crate::startup_net_pool::{Shared as Pools, lives};
use crate::{Args, Registry, RegistryError};

const LIB: &str = "libSceNet";
const RESOLVERS: usize = 32;
/// `SCE_NET_ERROR_RESOLVER_ENOSPACE` and `_NO_DNS` less the error base.
const ENOSPACE: u64 = 0xde;
const NO_DNS: u64 = 0xe1;
const EAFNOSUPPORT: u64 = 47;
const NAME_BYTES: u64 = 256;
const SECOND_MICROS: u64 = 1_000_000;
const NTOA_FLAGS: u64 = 0x1_0001;
const NAME_ONLY: u64 = 0x1_0000;

type Resolvers = Arc<Mutex<[bool; RESOLVERS]>>;

/// The NUL-terminated text at `at`, at most `most` bytes; empty for a null pointer.
pub(crate) fn read_text(args: &dyn Args, at: u64, most: u64) -> String {
    let mut text = Vec::new();
    let mut byte = [0u8; 1];
    while at != 0 && (text.len() as u64) < most {
        if args.read_memory(at + text.len() as u64, &mut byte).is_err() || byte[0] == 0 {
            break;
        }
        text.push(byte[0]);
    }
    String::from_utf8_lossy(&text).into_owned()
}

fn int(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn create(args: &dyn Args, pools: &Pools, resolvers: &Resolvers) -> Answer {
    let (name, pool, flags) = (
        int(args, 0),
        int(args, 1) as u32 as u64,
        int(args, 2) as u32,
    );
    if name == 0 || flags != 0 {
        return Err(Fail::Errno(EINVAL));
    }
    let mut slots = resolvers.lock().map_err(|_| Fail::Errno(EINVAL))?;
    let free = lives(pools, pool)
        .then(|| slots.iter().position(|taken| !taken))
        .flatten();
    let index = free.ok_or(Fail::Errno(ENOSPACE))?;
    slots[index] = true;
    Ok(index as u64)
}

fn known(resolvers: &Resolvers, id: u64) -> bool {
    resolvers
        .lock()
        .is_ok_and(|slots| slots.get(id as usize).copied().unwrap_or(false))
}

fn start_ntoa(args: &dyn Args, resolvers: &Resolvers) -> Answer {
    let (id, name, out) = (int(args, 0) as u32 as u64, int(args, 1), int(args, 2));
    let (limit, retries, flags) = (
        int(args, 3) as u32 as i32,
        int(args, 4) as u32 as i32,
        int(args, 5) as u32 as u64,
    );
    let limit = if limit == 0 {
        SECOND_MICROS as i32
    } else {
        limit
    };
    if (limit as i64) < SECOND_MICROS as i64 || retries < 0 || flags & !NTOA_FLAGS != 0 {
        return Err(Fail::Errno(EINVAL));
    }
    if !known(resolvers, id) {
        return Err(Fail::Errno(EBADF));
    }
    if name == 0 || out == 0 {
        return Err(Fail::Errno(EINVAL));
    }
    let text = read_text(args, name, NAME_BYTES);
    if flags & NAME_ONLY == 0
        && let Ok(address) = text.parse::<Ipv4Addr>()
    {
        args.write_memory(out, &address.octets())
            .map_err(|_| Fail::Errno(EFAULT))?;
        return Ok(0);
    }
    Err(Fail::Errno(NO_DNS))
}

fn inet_pton(args: &dyn Args) -> Answer {
    let (family, source, out) = (int(args, 0) as u32 as u64, int(args, 1), int(args, 2));
    if source == 0 {
        return Err(Fail::Errno(EINVAL));
    }
    if family != AF_INET && family != AF_INET6 {
        return Err(Fail::Errno(EAFNOSUPPORT));
    }
    let text = read_text(args, source, NAME_BYTES);
    let bytes = if family == AF_INET {
        text.parse::<Ipv4Addr>().ok().map(|a| a.octets().to_vec())
    } else {
        text.parse::<Ipv6Addr>().ok().map(|a| a.octets().to_vec())
    };
    let Some(bytes) = bytes else { return Ok(0) };
    args.write_memory(out, &bytes)
        .map_err(|_| Fail::Errno(EFAULT))?;
    Ok(1)
}

fn mac_address(args: &dyn Args) -> Answer {
    let (out, flags) = (int(args, 0), int(args, 1) as u32);
    if out == 0 || flags != 0 {
        return Err(Fail::Errno(EINVAL));
    }
    args.write_memory(out, &[0u8; 6])
        .map_err(|_| Fail::Errno(EFAULT))?;
    Ok(0)
}

fn destroy(args: &dyn Args, resolvers: &Resolvers) -> Answer {
    let id = int(args, 0) as u32 as usize;
    let mut slots = resolvers.lock().map_err(|_| Fail::Errno(EINVAL))?;
    match slots.get_mut(id) {
        Some(taken) if *taken => {
            *taken = false;
            Ok(0)
        }
        _ => Err(Fail::Errno(EBADF)),
    }
}

type Call = fn(&dyn Args, &Pools, &Resolvers) -> Answer;

const CALLS: &[(&str, &str, usize, Call)] = &[
    ("C4UgDHHPvdw", "sceNetResolverCreate", 3, create),
    ("kJlYH5uMAWI", "sceNetResolverDestroy", 1, |a, _, r| {
        destroy(a, r)
    }),
    ("Nd91WaWmG2w", "sceNetResolverStartNtoa", 6, |a, _, r| {
        start_ntoa(a, r)
    }),
    ("8Kcp5d-q1Uo", "sceNetInetPton", 3, |a, _, _| inet_pton(a)),
    ("6Oc0bLsIYe0", "sceNetGetMacAddress", 2, |a, _, _| {
        mac_address(a)
    }),
];

pub(super) fn register(
    registry: &mut Registry,
    pools: Pools,
    slots: &Slots,
) -> Result<(), RegistryError> {
    let resolvers = Resolvers::default();
    for &(nid, name, arity, call) in CALLS {
        let (pools, resolvers, slots) = (Arc::clone(&pools), Arc::clone(&resolvers), slots.clone());
        let function = move |args: &dyn Args| slots.answer(args, call(args, &pools, &resolvers));
        registry.register_with_arity(LIB, nid, name, arity, Arc::new(function))?;
    }
    Ok(())
}
