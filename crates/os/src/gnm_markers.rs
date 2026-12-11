//! libSceGnmDriver's debug markers: a NOP carrying a marker payload and the marker text. The push
//! and set forms carry a name, the push-color form a name and a colour, the pop and ding-dong
//! forms nothing. Each validates the reservation size (`packet_size + 2` words) and writes the
//! packet, answering 0, or -1 when the size does not match or the name is null.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:1100-1108` (ding dong), `:1110-1120`
//! (pop), `:1145-1164` (push), `:1166-1189` (set), `:1122-1143` (push colour), `:1192-1196`
//! (thread trace) and `:1168-1170` (set colour, both stubbed to 0); `pm4_cmds.h:234-246`
//! (the payload ids).

use std::sync::Arc;

use crate::gnm_packets::{NOP, REFUSED, header, write};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
const DEBUG_MARKER_PUSH: u32 = 0x6875_0001;
const DEBUG_MARKER_POP: u32 = 0x6875_0002;
const DEBUG_SET_MARKER: u32 = 0x6875_0003;
const DEBUG_COLOR_MARKER_PUSH: u32 = 0x6875_000e;
/// The longest marker name read (a guard against an unreadable pointer).
const NAME_LIMIT: usize = 4096;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    type Writer = fn(&dyn Args) -> Result<Value, RegistryError>;
    let calls: [(&str, &str, usize, Writer); 7] = [
        ("NfvOrNzy6sk", "sceGnmInsertDingDongMarker", 2, ding_dong),
        ("7qZVNgEu+SY", "sceGnmInsertPopMarker", 2, pop),
        ("W1Etj-jlW7Y", "sceGnmInsertPushMarker", 3, push),
        ("jiItzS6+22g", "sceGnmInsertSetMarker", 3, set),
        ("aPIZJTXC+cU", "sceGnmInsertPushColorMarker", 4, push_color),
        ("aj3L-iaFmyk", "sceGnmInsertSetColorMarker", 0, zero),
        ("URDgJcXhQOs", "sceGnmInsertThreadTraceMarker", 0, zero),
    ];
    for (nid, name, arity, writer) in calls {
        registry.register_with_arity(LIBRARY, nid, name, arity, Arc::new(writer))?;
    }
    Ok(())
}

fn zero(_: &dyn Args) -> Result<Value, RegistryError> {
    Ok(Value::Integer(0))
}

fn ding_dong(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = (
        args.integer(0).unwrap_or(0),
        args.integer(1).unwrap_or(0) as u32,
    );
    if buffer == 0 || size != 4 {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words = vec![header(NOP, 3, 0)];
    words.extend_from_slice(&[0, 0, 0]);
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

fn pop(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = (
        args.integer(0).unwrap_or(0),
        args.integer(1).unwrap_or(0) as u32,
    );
    if buffer == 0 || size != 6 {
        return Ok(Value::Integer(REFUSED));
    }
    let mut words = vec![header(NOP, 5, 0), DEBUG_MARKER_POP];
    words.extend_from_slice(&[0, 0, 0, 0]);
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

/// `((len + 8) >> 2) + ((len + 0xc) >> 3) * 2`: the marker packet's word count less two.
fn packet_size(len: u32) -> u32 {
    ((len + 8) >> 2) + ((len + 0xc) >> 3) * 2
}

/// The marker packet: `payload`, the name and its NUL, zero-padded to `packet_size` words; the
/// header's count is `packet_size`, so the packet is `packet_size + 2` words in all.
fn marker_packet(size: u32, payload: u32, name: &[u8]) -> Option<Vec<u32>> {
    let length = u32::try_from(name.len()).ok()?;
    let packet = packet_size(length);
    if packet + 2 != size {
        return None;
    }
    let mut raw = vec![0u8; (packet as usize + 1) * 4];
    raw[..4].copy_from_slice(&payload.to_le_bytes());
    let text = &name[..name.len().min((packet as usize + 1) * 4 - 4)];
    raw[4..4 + text.len()].copy_from_slice(text);
    let mut words = vec![header(NOP, packet + 1, 0)];
    words.extend(
        raw.as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w)),
    );
    Some(words)
}

fn push(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = (
        args.integer(0).unwrap_or(0),
        args.integer(1).unwrap_or(0) as u32,
    );
    let Some(name) = read_name(args, args.integer(2).unwrap_or(0), false) else {
        return Ok(Value::Integer(REFUSED));
    };
    let Some(words) = marker_packet(size, DEBUG_MARKER_PUSH, &name) else {
        return Ok(Value::Integer(REFUSED));
    };
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

fn set(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = (
        args.integer(0).unwrap_or(0),
        args.integer(1).unwrap_or(0) as u32,
    );
    let Some(name) = read_name(args, args.integer(2).unwrap_or(0), false) else {
        return Ok(Value::Integer(REFUSED));
    };
    let Some(words) = marker_packet(size, DEBUG_SET_MARKER, &name) else {
        return Ok(Value::Integer(REFUSED));
    };
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

/// `sceGnmInsertPushColorMarker(cmdbuf, size, marker, color)`: the same packet with the colour
/// eight bytes after the name's NUL.
fn push_color(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = (
        args.integer(0).unwrap_or(0),
        args.integer(1).unwrap_or(0) as u32,
    );
    let color = args.integer(3).unwrap_or(0) as u32;
    let Some(name) = read_name(args, args.integer(2).unwrap_or(0), true) else {
        return Ok(Value::Integer(REFUSED));
    };
    let length = (name.len() - 1) as u32;
    let packet = ((length + 0xc) >> 2) + ((length + 0x10) >> 3) * 2;
    if packet + 2 != size {
        return Ok(Value::Integer(REFUSED));
    }
    let mut raw = vec![0u8; (packet as usize + 1) * 4];
    raw[..4].copy_from_slice(&DEBUG_COLOR_MARKER_PUSH.to_le_bytes());
    let marker_len = name.len();
    if 4 + marker_len + 12 > raw.len() {
        return Ok(Value::Integer(REFUSED));
    }
    raw[4..4 + marker_len].copy_from_slice(&name);
    raw[4 + marker_len + 8..4 + marker_len + 12].copy_from_slice(&color.to_le_bytes());
    let mut words = vec![header(NOP, packet + 1, 0)];
    words.extend(
        raw.as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w)),
    );
    write(args, buffer, &words)?;
    Ok(Value::Integer(0))
}

/// The name at `address` with its terminating NUL, or `None` for a null or unreadable pointer.
fn read_name(args: &dyn Args, address: u64, with_nul: bool) -> Option<Vec<u8>> {
    if address == 0 {
        return None;
    }
    let mut name = Vec::new();
    for at in 0..NAME_LIMIT as u64 {
        let mut byte = [0u8];
        args.read_memory(address + at, &mut byte).ok()?;
        name.push(byte[0]);
        if byte[0] == 0 {
            if !with_nul {
                name.pop();
            }
            return Some(name);
        }
    }
    None
}
