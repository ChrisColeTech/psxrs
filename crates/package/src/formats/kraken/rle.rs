//! NewLZ RLE entropy arrays: literal bytes grow from the front while commands are consumed from
//! the back. Commands copy literals, repeat the current fill byte, or change that fill byte.

use super::entropy;
use super::{R, Status};

pub(crate) fn decode(body: &[u8], output: &mut [u8], depth: usize) -> R<()> {
    let Some(&first) = body.first() else {
        return Err(Status::Malformed);
    };
    if body.len() == 1 {
        output.fill(first);
        return Ok(());
    }
    let nested;
    let (literals, commands, shared) = if first == 0 {
        (&body[1..], &body[1..], true)
    } else {
        let (used, bytes) = entropy::decode_bytes_depth(body, output.len(), depth + 1)?;
        nested = bytes;
        (
            &nested[..],
            body.get(used..).ok_or(Status::Malformed)?,
            false,
        )
    };
    let (mut literal_at, mut command_at, mut output_at) = (0usize, commands.len(), 0usize);
    let mut fill = 0u8;
    while output_at < output.len() {
        let floor = if shared { literal_at } else { 0 };
        let command = pop(commands, &mut command_at, floor)?;
        let (copy, repeat) = match command {
            0x30..=0xFF => (usize::from(!command & 0x0F), usize::from(command >> 4)),
            0x10..=0x2F => {
                let low = pop(commands, &mut command_at, floor)?;
                let value = (usize::from(command) << 8 | usize::from(low)) - 0x1000;
                (value & 0x3F, value >> 6)
            }
            0x09..=0x0F => {
                let low = pop(commands, &mut command_at, floor)?;
                (
                    0,
                    ((usize::from(command - 9) << 8 | usize::from(low)) + 1) * 128,
                )
            }
            0x02..=0x08 => {
                let low = pop(commands, &mut command_at, floor)?;
                (
                    ((usize::from(command - 2) << 8 | usize::from(low)) + 1) * 64,
                    0,
                )
            }
            0x01 => {
                let ceiling = if shared { command_at } else { literals.len() };
                fill = *literals
                    .get(literal_at)
                    .filter(|_| literal_at < ceiling)
                    .ok_or(Status::Malformed)?;
                literal_at += 1;
                continue;
            }
            0x00 => (15, 0),
        };
        let ceiling = if shared { command_at } else { literals.len() };
        let literal_end = literal_at
            .checked_add(copy)
            .filter(|end| *end <= ceiling)
            .ok_or(Status::Malformed)?;
        let output_end = output_at
            .checked_add(copy + repeat)
            .filter(|end| *end <= output.len())
            .ok_or(Status::Malformed)?;
        output[output_at..output_at + copy].copy_from_slice(&literals[literal_at..literal_end]);
        output[output_at + copy..output_end].fill(fill);
        literal_at = literal_end;
        output_at = output_end;
    }
    let literals_end = if shared { command_at } else { literals.len() };
    if literal_at != literals_end || (!shared && command_at != 0) {
        return Err(Status::Malformed);
    }
    Ok(())
}

fn pop(commands: &[u8], at: &mut usize, floor: usize) -> R<u8> {
    if *at <= floor {
        return Err(Status::Malformed);
    }
    *at -= 1;
    commands.get(*at).copied().ok_or(Status::Malformed)
}
