//! Where the parser reads next. A run is inside a stack of buffers (`Frame`s): the submitted
//! one, then each a jump calls. A **call** runs its buffer and returns to the packet after the
//! jump; one from a buffer's last packet replaces that buffer instead, since nothing is left to
//! return to. A **chain** replaces the buffer it is in, and so returns where that one would.
//! A jump of no words does nothing.
//!
//! A **skip** reads the word at its address when its packet runs and, when that is 0, moves
//! past the next `count` words, which must be in the same buffer. A **rewind** that is not
//! valid holds the parser until the title makes it valid (its patch), finishing the draws
//! first, as a wait does; then, valid or not, the rest of its buffer is read again from memory,
//! where the title may have written packets after the submit.
//!
//! Each of the three reads guest memory when it runs, so each is a point where the GPU acts on
//! what the CPU did (`Core::points`). reference-matched: rps5e `agc/pm4/interp.rs`
//! (`enter`, `cond_exec`, `REWIND`).

use std::sync::atomic::Ordering;

use super::{Outside, device, effects};
use crate::constants::gfx10::{CALL_DEPTH, WAIT_LIMIT};
use crate::formats::pm4;
use crate::model::Error;
use crate::model::gfx10::Command;
use crate::services::flushes::Flush;

const VALID: u64 = 1 << 31;

/// A buffer the parser is in: its words as read, and the next one to run.
pub(super) struct Frame {
    pub(super) address: u64,
    pub(super) words: Vec<u32>,
    pub(super) offset: usize,
    /// Whether a jump led here; the first buffer is the submitted one.
    pub(super) jumped: bool,
}

impl Frame {
    pub(super) fn new(address: u64, words: Vec<u32>) -> Self {
        Self {
            address,
            words,
            offset: 0,
            jumped: false,
        }
    }

    fn read(outside: Outside<'_>, address: u64, words: u32) -> Result<Self, Error> {
        let mut frame = Self::new(address, Vec::new());
        frame.jumped = true;
        frame.reload(outside, words as usize)?;
        Ok(frame)
    }

    /// Reads its words from the next one up to `end` again.
    fn reload(&mut self, outside: Outside<'_>, end: usize) -> Result<(), Error> {
        let start = self.address + self.offset as u64 * 4;
        let mut bytes = vec![0; end.saturating_sub(self.offset) * 4];
        outside.memory.read(start, &mut bytes)?;
        self.words.truncate(self.offset);
        self.words.extend(pm4::words(&bytes)?);
        Ok(())
    }

    /// Where the packet at `offset` is; the diagnostic's lines name it (`diagnostic::at`).
    pub(super) fn place(&self) -> Place {
        super::dispatch::diagnostic::at(self.address, self.offset);
        Place {
            address: self.address,
            jumped: self.jumped,
        }
    }
}

/// Which buffer a packet is in, for its errors.
#[derive(Clone, Copy)]
pub(super) struct Place {
    address: u64,
    jumped: bool,
}

impl Place {
    /// A reason, with the buffer it happened in when a jump led there.
    pub(super) fn named(self, reason: impl std::fmt::Display) -> String {
        match self.jumped {
            true => format!(
                "in the buffer at {:#x} a jump led to: {reason}",
                self.address
            ),
            false => reason.to_string(),
        }
    }
}

/// A command that moves the parser, without the words it was read from.
#[derive(Clone, Copy)]
pub(super) enum Flow {
    Jump {
        address: u64,
        words: u32,
        chain: bool,
    },
    Skip {
        address: u64,
        count: u32,
    },
    Rewind {
        valid: bool,
    },
}

impl Flow {
    pub(super) fn of(command: &Command<'_>) -> Option<Self> {
        Some(match *command {
            Command::Jump {
                address,
                words,
                chain,
            } => Self::Jump {
                address,
                words,
                chain,
            },
            Command::Skip { address, count } => Self::Skip { address, count },
            Command::Rewind { valid } => Self::Rewind { valid },
            _ => return None,
        })
    }
}

/// Runs `flow`, whose packet was at word `at` of the top buffer; that buffer's next word is
/// already the one after the packet.
pub(super) fn follow(
    flow: Flow,
    at: usize,
    frames: &mut Vec<Frame>,
    outside: Outside<'_>,
) -> Result<(), Error> {
    outside.points.fetch_add(1, Ordering::Relaxed);
    let depth = frames.len();
    let Some(top) = frames.last_mut() else {
        return Err(Error::Request("a gfx10 packet ran outside a buffer".into()));
    };
    match flow {
        Flow::Jump { words: 0, .. } => {}
        Flow::Jump {
            address: 0, words, ..
        } => {
            return Err(format!("a jump to address 0 for {words} words").into());
        }
        Flow::Jump {
            address,
            words,
            chain,
        } => {
            let next = Frame::read(outside, address, words)?;
            if chain || top.offset >= top.words.len() {
                *top = next;
            } else if depth >= CALL_DEPTH {
                return Err(format!("a call to {address:#x} {depth} buffers deep").into());
            } else {
                frames.push(next);
            }
        }
        Flow::Skip { address: 0, .. } => return Err("a skip on address 0".to_owned().into()),
        Flow::Skip { address, count } => {
            let mut word = [0; 4];
            outside.memory.read(address, &mut word)?;
            if u32::from_le_bytes(word) == 0 {
                let end = top.offset + count as usize;
                if end > top.words.len() {
                    let left = top.words.len() - top.offset;
                    return Err(format!("a skip of {count} words, {left} are left").into());
                }
                top.offset = end;
            }
        }
        Flow::Rewind { valid } => {
            if !valid {
                device::finish(outside.source, Flush::Wait)?;
                let control = top.address + (at as u64 + 1) * 4;
                effects::wait(outside.memory, control, false, WAIT_LIMIT, |value| {
                    value & VALID != 0
                })?;
            }
            let end = top.words.len();
            top.reload(outside, end)?;
        }
    }
    Ok(())
}
