//! What a refused buffer still holds, from the refused packet on: the state of every draw, and
//! each effect that did not happen. It uses the executor's decoder and state, on a copy of the
//! state. It reads register tables but **changes nothing**: no memory, labels, waits, flips or
//! interrupts. A packet it cannot read ends it, and it says how far it got. With the draw log
//! on, it also reads each draw's vertices for their z, and still draws nothing.

use std::fmt::Write;

use super::{Outside, State, describe, device};
use crate::formats::gfx10::decode;
use crate::model::gfx10::Command;

pub(super) fn rest(words: &[u32], start: usize, mut state: State, outside: Outside<'_>) -> String {
    let displays = match outside.display.buffers() {
        Ok(displays) => displays,
        Err(error) => return format!("no report: the display buffers are not known: {error}"),
    };
    let mut text = String::from("from here on, for the report only (nothing below was done):\n");
    for (index, address) in &displays {
        let _ = writeln!(text, "display buffer {index}: {address:#x}");
    }
    let (mut offset, mut draws) = (start, 0);
    while offset < words.len() {
        let step = decode(words, offset).and_then(|(command, length)| {
            let changed = state.apply(&command, outside.memory)?;
            Ok((command, length, changed))
        });
        let (command, length, changed) = match step {
            Ok(step) => step,
            Err(reason) => {
                let _ = writeln!(
                    text,
                    "the report ends at word {offset:#06x} of {:#06x}, after {draws} draws: \
                     {reason}",
                    words.len()
                );
                return text;
            }
        };
        match command {
            Command::Draw {
                source,
                count,
                initiator,
            } => {
                draws += 1;
                let _ = writeln!(text, "draw {draws} at word {offset:#06x}");
                text += &describe::draw(&state, source, count, initiator, &displays);
                if let Some(z) = device::report_depths(outside, &state, source, count) {
                    let _ = writeln!(text, "  vertex z: {z}");
                }
            }
            Command::Nothing | Command::Ordering => {}
            _ if changed => {}
            other => {
                let _ = writeln!(text, "word {offset:#06x}: not done: {other:x?}");
            }
        }
        offset += length;
    }
    let _ = writeln!(text, "the report reached the end: {draws} draws");
    text
}
