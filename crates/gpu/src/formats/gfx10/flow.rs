//! The gfx10 packets that move the parser, field by field.
//!
//! - **Jump** (`INDIRECT_BUFFER`, 4 words): the target (its low two bits are not address
//!   bits), its high half, and the control: the size in words (bits 0-19), chain (20), the
//!   bits the library always sets (21, 23 on a compute queue, 24-27) and the cache policy
//!   (28-29). The 14-word conditional form is refused.
//! - **Skip** (`COND_EXEC`, 5 words): the address (aligned), its high half, 0, and the words
//!   to skip (14 bits).
//! - **Rewind** (2 words): valid (bit 31) and offload (bit 24).
//!
//! reference-matched: rps5e `agc/pm4/interp.rs` (`indirect_buffer`, `cond_exec`, `REWIND`),
//! `agc/builders.rs:580-660`.

use super::wide;
use crate::model::gfx10::Command;

const SIZE: u32 = 0xf_ffff;
const CHAIN: u32 = 1 << 20;
const JUMP_CONTROL: u32 = 0x3fbf_ffff;
const VALID: u32 = 1 << 31;
const OFFLOAD: u32 = 1 << 24;

fn refuse<T>(name: &str, body: &[u32]) -> Result<T, String> {
    Err(format!("{name} with words {body:x?}"))
}

pub(super) fn jump(body: &[u32]) -> Result<Command<'_>, String> {
    let &[low, high, control] = body else {
        return refuse("INDIRECT_BUFFER", body);
    };
    if control & !JUMP_CONTROL != 0 {
        return refuse("INDIRECT_BUFFER", body);
    }
    Ok(Command::Jump {
        address: wide(low & !3, high),
        words: control & SIZE,
        chain: control & CHAIN != 0,
    })
}

pub(super) fn skip(body: &[u32]) -> Result<Command<'_>, String> {
    match *body {
        [low, high, 0, count] if low & 3 == 0 && count <= 0x3fff => Ok(Command::Skip {
            address: wide(low, high),
            count,
        }),
        _ => refuse("COND_EXEC", body),
    }
}

pub(super) fn rewind(body: &[u32]) -> Result<Command<'_>, String> {
    match *body {
        [control] if control & !(VALID | OFFLOAD) == 0 => Ok(Command::Rewind {
            valid: control & VALID != 0,
        }),
        _ => refuse("REWIND", body),
    }
}
