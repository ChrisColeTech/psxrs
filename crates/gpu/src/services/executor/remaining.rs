//! After a stop: the packets that were not run, so that one run shows what a title needs.
//! Only a stop makes this list, and making it changes nothing: it reads the buffers the
//! packets point at, and nothing else. It names packets and counts their words, and shows no
//! data.

use os::GuestAccess;

use super::{NESTING_LIMIT, constant_packets, memory};
use crate::constants::opcodes::{INDIRECT_BUFFER, INDIRECT_BUFFER_CONSTANT};
use crate::formats::pm4::{self, Packet};

/// Adds a line for each packet from word `at`, with those of the indirect buffers they point
/// at below them, and the reason where the words stop making sense.
pub(super) fn list(
    lines: &mut Vec<String>,
    stream: &str,
    (words, at): (&[u32], usize),
    depth: u32,
    guest: &dyn GuestAccess,
) {
    for packet in pm4::packets(words.get(at..).unwrap_or_default()) {
        let (offset, packet) = match packet {
            Ok(found) => found,
            Err(error) => {
                lines.push(format!("{stream} counted from word {at}: {error}"));
                return;
            }
        };
        let inner = match packet {
            Packet::Operation { opcode, body, .. } if opcode == INDIRECT_BUFFER => {
                Some(memory::indirect(body, guest))
            }
            Packet::Operation { opcode, body, .. } if opcode == INDIRECT_BUFFER_CONSTANT => {
                Some(constant_packets::indirect(body, guest).map(|(_, words)| words))
            }
            _ => None,
        };
        let (word, name, count) = (at + offset, pm4::describe(&packet), packet.size());
        lines.push(format!("{stream} word {word}: {name}, {count} words"));
        let below = format!("{stream} word {word} >");
        match inner {
            None => {}
            Some(Err(reason)) => lines.push(format!("{below} not read: {reason}")),
            Some(Ok(_)) if depth == NESTING_LIMIT => {
                lines.push(format!("{below} not listed: it nests too deep"));
            }
            Some(Ok(words)) => list(lines, &below, (&words, 0), depth + 1, guest),
        }
    }
}
