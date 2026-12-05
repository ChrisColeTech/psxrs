//! Socket options: FreeBSD's names and value layouts on the guest side, Winsock's on the host.
//! The integer options have the same numbers on both (both are BSD's, `ws2def.h`,
//! `ws2ipdef.h`); `SO_LINGER` is two `int`s on FreeBSD and two `u_short`s on Winsock;
//! the time-outs are a `timeval` (16 bytes) on FreeBSD and milliseconds on Winsock;
//! `SO_NBIO` (0x1200) is the console's own non-blocking switch (rps5e `ps5hle/net.rs:65-110`);
//! `SO_REUSEPORT` has no Winsock form, so the host gets `SO_REUSEADDR`, which on Windows
//! likewise lets a second socket bind the port. Any other option stops by name.

use super::{Answer, EFAULT, EINVAL, Fail, Table};
use crate::{Args, RegistryError};

const SOL_SOCKET: u64 = 0xffff;
const IPPROTO_IP: u64 = 0;
const IPPROTO_TCP: u64 = 6;
const IPPROTO_IPV6: u64 = 41;
const SO_REUSEADDR: u64 = 0x4;
const SO_LINGER: u64 = 0x80;
const SO_REUSEPORT: u64 = 0x200;
const SO_SNDTIMEO: u64 = 0x1005;
const SO_RCVTIMEO: u64 = 0x1006;
const SO_NBIO: u64 = 0x1200;
const TIMEVAL_BYTES: usize = 16;

/// Options passed through as one `int` (level, name).
const INTEGERS: &[(u64, u64)] = &[
    (SOL_SOCKET, SO_REUSEADDR),
    (SOL_SOCKET, 0x8),    // SO_KEEPALIVE
    (SOL_SOCKET, 0x20),   // SO_BROADCAST
    (SOL_SOCKET, 0x1001), // SO_SNDBUF
    (SOL_SOCKET, 0x1002), // SO_RCVBUF
    (SOL_SOCKET, 0x1007), // SO_ERROR (read only)
    (SOL_SOCKET, 0x1008), // SO_TYPE (read only)
    (IPPROTO_TCP, 0x1),   // TCP_NODELAY
    (IPPROTO_IP, 0x3),    // IP_TOS
    (IPPROTO_IP, 0x4),    // IP_TTL
    (IPPROTO_IP, 0xa),    // IP_MULTICAST_TTL
    (IPPROTO_IP, 0xb),    // IP_MULTICAST_LOOP
    (IPPROTO_IPV6, 0x1b), // IPV6_V6ONLY
];
/// Options passed through as their bytes: an `in_addr`, an `ip_mreq`.
const BYTES: &[(u64, u64)] = &[(IPPROTO_IP, 0x9), (IPPROTO_IP, 0xc), (IPPROTO_IP, 0xd)];

fn unknown(call: &str, level: u64, name: u64) -> Fail {
    let what = format!("{call}: level {level:#x} option {name:#x}");
    Fail::Stop(RegistryError::new("socket option", what, "not carried"))
}

fn read(args: &dyn Args, at: u64, length: u64) -> Result<Vec<u8>, Fail> {
    if at == 0 {
        return Err(Fail::Errno(EFAULT));
    }
    let mut bytes = vec![0u8; length.min(64) as usize];
    args.read_memory(at, &mut bytes)
        .map_err(|_| Fail::Errno(EFAULT))?;
    Ok(bytes)
}

/// The little-endian integer in up to the first four bytes (a `u_char` option is one byte).
fn integer(bytes: &[u8]) -> u32 {
    let mut word = [0u8; 4];
    let used = bytes.len().min(4);
    word[..used].copy_from_slice(&bytes[..used]);
    u32::from_le_bytes(word)
}

pub(crate) fn set(args: &dyn Args, table: &Table, id: u64, option: [u64; 4]) -> Answer {
    let [level, name, at, length] = option;
    let socket = table.host(id, "setsockopt")?;
    let bytes = read(args, at, length)?;
    let host = |level: u64, name: u64, value: &[u8]| {
        socket
            .set_option(level as i32, name as i32, value)
            .map(|()| 0)
            .map_err(|code| Fail::Errno(u64::from(code)))
    };
    match (level, name) {
        (SOL_SOCKET, SO_NBIO) => {
            let on = integer(&bytes) != 0;
            socket
                .set_nonblocking(on)
                .map_err(|code| Fail::Errno(u64::from(code)))?;
            if let Some(entry) = table.lock().get_mut(&(id as u32)) {
                entry.nonblocking = on;
            }
            Ok(0)
        }
        (SOL_SOCKET, SO_REUSEPORT) if bytes.len() >= 4 => host(level, SO_REUSEADDR, &bytes[..4]),
        (SOL_SOCKET, SO_LINGER) if bytes.len() >= 8 => {
            let on = integer(&bytes[..4]).min(0xffff) as u16;
            let seconds = integer(&bytes[4..8]).min(0xffff) as u16;
            host(
                level,
                name,
                &[on.to_le_bytes(), seconds.to_le_bytes()].concat(),
            )
        }
        (SOL_SOCKET, SO_SNDTIMEO | SO_RCVTIMEO) if bytes.len() >= TIMEVAL_BYTES => {
            let seconds = u64::from_le_bytes(bytes[..8].try_into().unwrap_or_default());
            let micros = u64::from_le_bytes(bytes[8..16].try_into().unwrap_or_default());
            if micros >= 1_000_000 || seconds > u64::from(u32::MAX) {
                return Err(Fail::Errno(EINVAL));
            }
            let total = seconds * 1_000_000 + micros;
            // A time-out under a millisecond still waits: Winsock's 0 would mean forever.
            let millis = total.div_ceil(1000).min(u64::from(u32::MAX)) as u32;
            host(level, name, &millis.to_le_bytes())?;
            if let Some(entry) = table.lock().get_mut(&(id as u32)) {
                entry.timeouts[usize::from(name == SO_RCVTIMEO)] = total;
            }
            Ok(0)
        }
        _ if INTEGERS.contains(&(level, name)) && !bytes.is_empty() => {
            host(level, name, &integer(&bytes).to_le_bytes())
        }
        _ if BYTES.contains(&(level, name)) => host(level, name, &bytes),
        _ if INTEGERS.contains(&(level, name))
            || [SO_LINGER, SO_SNDTIMEO, SO_RCVTIMEO, SO_REUSEPORT].contains(&name) =>
        {
            Err(Fail::Errno(EINVAL))
        }
        _ => Err(unknown("setsockopt", level, name)),
    }
}

pub(crate) fn get(args: &dyn Args, table: &Table, id: u64, option: [u64; 4]) -> Answer {
    let [level, name, at, length_at] = option;
    let socket = table.host(id, "getsockopt")?;
    let room = u64::from(integer(&read(args, length_at, 4)?));
    let value: Vec<u8> = match (level, name) {
        (SOL_SOCKET, SO_NBIO) => {
            let on = table
                .lock()
                .get(&(id as u32))
                .is_some_and(|s| s.nonblocking);
            u32::from(on).to_le_bytes().to_vec()
        }
        (SOL_SOCKET, SO_SNDTIMEO | SO_RCVTIMEO) => {
            let index = usize::from(name == SO_RCVTIMEO);
            let total = table
                .lock()
                .get(&(id as u32))
                .map_or(0, |s| s.timeouts[index]);
            [
                (total / 1_000_000).to_le_bytes(),
                (total % 1_000_000).to_le_bytes(),
            ]
            .concat()
        }
        _ => {
            let host_name = if (level, name) == (SOL_SOCKET, SO_REUSEPORT) {
                SO_REUSEADDR
            } else {
                name
            };
            let known = INTEGERS.contains(&(level, name))
                || BYTES.contains(&(level, name))
                || (level, name) == (SOL_SOCKET, SO_REUSEPORT)
                || (level, name) == (SOL_SOCKET, SO_LINGER);
            if !known {
                return Err(unknown("getsockopt", level, name));
            }
            let mut bytes = [0u8; 8];
            let read = socket
                .option(level as i32, host_name as i32, &mut bytes)
                .map_err(|code| Fail::Errno(u64::from(code)))?;
            if name == SO_LINGER {
                let on = u32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
                let seconds = u32::from(u16::from_le_bytes([bytes[2], bytes[3]]));
                [on.to_le_bytes(), seconds.to_le_bytes()].concat()
            } else if BYTES.contains(&(level, name)) {
                bytes[..read].to_vec()
            } else {
                integer(&bytes[..read]).to_le_bytes().to_vec()
            }
        }
    };
    let shown = (room as usize).min(value.len());
    if at == 0 {
        return Err(Fail::Errno(EFAULT));
    }
    args.write_memory(at, &value[..shown])
        .map_err(|_| Fail::Errno(EFAULT))?;
    args.write_memory(length_at, &(shown as u32).to_le_bytes())
        .map_err(|_| Fail::Errno(EFAULT))?;
    Ok(0)
}
