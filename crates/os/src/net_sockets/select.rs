//! `select(nfds, readfds, writefds, exceptfds, timeout)` over the guest's descriptors.
//! FreeBSD's `fd_set` is 1024 bits in 64-bit words (descriptor `d` is bit `d % 64` of word
//! `d / 64`), and the time-out a `timeval` (seconds, microseconds; null waits until one is
//! ready). A socket's readiness is the host's; a peer-to-peer socket never has data and can
//! always send; any other descriptor is a file, which FreeBSD always reports ready (`select(2)`:
//! regular files always select true).

use std::sync::Arc;
use std::time::Duration;

use super::{Answer, EFAULT, EINVAL, Fail, Table};
use crate::services::platform::{HostSocket, sockets_ready};
use crate::{Args, RegistryError};

const SET_BITS: u64 = 1024;
const WORD_BITS: u64 = 64;

enum Kind {
    Host(Arc<HostSocket>),
    Logical,
    File,
}

fn read_words(args: &dyn Args, at: u64, words: usize) -> Result<Vec<u64>, Fail> {
    let mut bytes = vec![0u8; words * 8];
    if at != 0 {
        args.read_memory(at, &mut bytes)
            .map_err(|_| Fail::Errno(EFAULT))?;
    }
    Ok(bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|word| u64::from_le_bytes(*word))
        .collect())
}

fn timeout(args: &dyn Args, at: u64) -> Result<Option<Duration>, Fail> {
    if at == 0 {
        return Ok(None);
    }
    let mut raw = [0u8; 16];
    args.read_memory(at, &mut raw)
        .map_err(|_| Fail::Errno(EFAULT))?;
    let seconds = i64::from_le_bytes(raw[..8].try_into().unwrap_or_default());
    let micros = i64::from_le_bytes(raw[8..].try_into().unwrap_or_default());
    if seconds < 0 || !(0..1_000_000).contains(&micros) {
        return Err(Fail::Errno(EINVAL));
    }
    Ok(Some(
        Duration::from_secs(seconds as u64) + Duration::from_micros(micros as u64),
    ))
}

/// `sets` are the three guest `fd_set` addresses (0 for none), `limit` the `timeval`'s.
pub(crate) fn select(
    args: &dyn Args,
    table: &Table,
    count: u64,
    sets: [u64; 3],
    limit: u64,
) -> Answer {
    if count > SET_BITS {
        return Err(Fail::Errno(EINVAL));
    }
    let words = count.div_ceil(WORD_BITS) as usize;
    let wait = timeout(args, limit)?;
    let mut asked = [Vec::new(), Vec::new(), Vec::new()];
    for (which, &at) in sets.iter().enumerate() {
        let bits = read_words(args, at, words)?;
        for descriptor in 0..count {
            if bits[(descriptor / WORD_BITS) as usize] >> (descriptor % WORD_BITS) & 1 != 0 {
                let kind = match table.lock().get(&(descriptor as u32)) {
                    Some(socket) => socket.host.clone().map_or(Kind::Logical, Kind::Host),
                    None => Kind::File,
                };
                asked[which].push((descriptor, kind));
            }
        }
    }
    let mut ready = [
        vec![false; asked[0].len()],
        vec![false; asked[1].len()],
        vec![false; asked[2].len()],
    ];
    let mut at_once = false;
    for (which, list) in asked.iter().enumerate() {
        for (index, (_, kind)) in list.iter().enumerate() {
            let now = match kind {
                Kind::File => which != 2,
                Kind::Logical => which == 1,
                Kind::Host(_) => false,
            };
            ready[which][index] = now;
            at_once |= now;
        }
    }
    let hosts: [Vec<(usize, &HostSocket)>; 3] = std::array::from_fn(|which| {
        asked[which]
            .iter()
            .enumerate()
            .filter_map(|(index, (_, kind))| match kind {
                Kind::Host(socket) => Some((index, &**socket)),
                _ => None,
            })
            .collect()
    });
    let wait = if at_once { Some(Duration::ZERO) } else { wait };
    if hosts.iter().all(Vec::is_empty) {
        match wait {
            Some(wait) => std::thread::sleep(wait),
            None => {
                let what = format!("{count} descriptors, no socket and no time-out");
                return Err(Fail::Stop(RegistryError::new(
                    "select",
                    what,
                    "would wait forever",
                )));
            }
        }
    } else {
        let lists: [Vec<&HostSocket>; 3] =
            std::array::from_fn(|which| hosts[which].iter().map(|&(_, socket)| socket).collect());
        let marks = sockets_ready([&lists[0], &lists[1], &lists[2]], wait)
            .map_err(|code| Fail::Errno(u64::from(code)))?;
        for which in 0..3 {
            for (&(index, _), &mark) in hosts[which].iter().zip(&marks[which]) {
                ready[which][index] = mark;
            }
        }
    }
    let mut total = 0;
    for (which, &at) in sets.iter().enumerate() {
        if at == 0 {
            continue;
        }
        let mut bits = vec![0u64; words];
        for ((descriptor, _), &mark) in asked[which].iter().zip(&ready[which]) {
            if mark {
                bits[(descriptor / WORD_BITS) as usize] |= 1 << (descriptor % WORD_BITS);
                total += 1;
            }
        }
        let bytes: Vec<u8> = bits.iter().flat_map(|word| word.to_le_bytes()).collect();
        args.write_memory(at, &bytes)
            .map_err(|_| Fail::Errno(EFAULT))?;
    }
    Ok(total)
}
