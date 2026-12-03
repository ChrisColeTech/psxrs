use std::io::{self, Write};

use crate::constants::control::INVALID_REPLY;

/// Every server route passes here: command, action, parser error, timeout and closing error.
/// Preserve multiline payloads, but publish exactly one final LF and never an empty reply.
pub fn write(writer: &mut impl Write, reply: &str) -> io::Result<()> {
    let text = reply.trim_end_matches(['\r', '\n']);
    let text = if text.trim().is_empty() || text.contains('\0') {
        INVALID_REPLY
    } else {
        text
    };
    writer.write_all(text.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()
}

#[cfg(test)]
#[path = "tests/reply.rs"]
mod tests;
