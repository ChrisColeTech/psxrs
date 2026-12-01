//! The constant engine: it runs a constant command buffer beside its draw buffer. The draw
//! stream leads, and this one runs only when a counter says the draw stream needs it, up to
//! the increment that satisfies it; what is left runs after the draw buffer. A dump therefore
//! never lands before the counters need it, and every switch is at a counter packet, so the
//! order is the same on every run. Streams that order their dumps with the counters give the
//! same result in any order the counters allow, and this is one of them.
//! Documented: AMD's Southern Islands programming guide, 1.3.3 (one constant increment before
//! each draw, one draw increment after it, and the draw engine waits for the difference to be
//! above zero), 2.3.2, 2.3.7 (the constant engine waits for that difference to be below the
//! packet's), 2.5.8 and 2.5.16 (the increments' and the draw wait's own word is a dummy).
//! reference-matched: AnyPS5 `Export.cpp:318-363`, rps5e `interp.rs:855-877` (the same
//! comparisons); shadPS4Plus `liverpool.cpp:188-191` subtracts the other way round.

use os::GuestAccess;

use super::NESTING_LIMIT;
use super::constant_packets::{ConstantRam, exactly, indirect};
use crate::constants::opcodes::*;
use crate::formats::pm4::{self, Packet};
use crate::model::Error;

/// A buffer being run and the word its next packet starts at.
pub(super) struct Frame {
    pub address: u64,
    pub words: Vec<u32>,
    pub at: usize,
}

enum Step {
    Ran,
    /// The next packet waits for the difference to be below this.
    Waits(u32),
    Ended,
}

pub(super) struct ConstantEngine {
    ram: ConstantRam,
    /// How often each engine's counter was incremented; both last as long as the executor.
    constant: u64,
    draw: u64,
    /// The current constant buffer and the indirect buffers it is in; `None` outside a pair
    /// that has one.
    stream: Option<Vec<Frame>>,
}

impl ConstantEngine {
    pub fn new() -> Self {
        Self {
            ram: ConstantRam::new(),
            constant: 0,
            draw: 0,
            stream: None,
        }
    }

    /// Starts a constant buffer; `end` leaves it, whatever this returns. Both counters must be
    /// where the same number of increments leaves them, which is the documented use: whether a
    /// new buffer resets them is not documented (shadPS4Plus does, AnyPS5 does not), and only
    /// unequal counters could show it.
    pub fn begin(&mut self, address: u64, words: Vec<u32>) -> Result<(), Error> {
        let at = 0;
        self.stream = Some(vec![Frame { address, words, at }]);
        if self.constant != self.draw {
            return Err(Error::Submitted(format!(
                "constant command buffer at {address:#x}: earlier buffers left the counters \
                 unequal ({}), and whether a new one resets them is not documented",
                self.counters()
            )));
        }
        Ok(())
    }

    /// Leaves the buffer, finished or not, and returns what of it was not run.
    pub fn end(&mut self) -> Vec<Frame> {
        self.stream.take().unwrap_or_default()
    }

    /// The draw stream's wait, and its increment, need the constant counter ahead. Without a
    /// constant buffer there is nothing to wait for.
    pub fn catch_up(&mut self, memory: &dyn GuestAccess) -> Result<(), Error> {
        while self.stream.is_some() && self.constant <= self.draw {
            match self.step(memory)? {
                Step::Ran => {}
                Step::Waits(difference) => return Err(self.stuck(difference, "waits")),
                Step::Ended => {
                    return Err(Error::Submitted(format!(
                        "the draw stream needs the constant counter ahead and the constant \
                         command buffer has ended ({})",
                        self.counters()
                    )));
                }
            }
        }
        Ok(())
    }

    /// The draw stream's increment: the draws before it are done. Outside a pair with a
    /// constant buffer nothing is counted.
    pub fn draws_done(&mut self, memory: &dyn GuestAccess) -> Result<(), Error> {
        self.catch_up(memory)?;
        if self.stream.is_some() {
            self.draw += 1;
        }
        Ok(())
    }

    /// Runs what is left, once the draw buffer has ended.
    pub fn finish(&mut self, memory: &dyn GuestAccess) -> Result<(), Error> {
        loop {
            match self.step(memory)? {
                Step::Ran => {}
                Step::Waits(difference) => return Err(self.stuck(difference, "has ended")),
                Step::Ended => return Ok(()),
            }
        }
    }

    fn counters(&self) -> String {
        format!("constant {}, draw {}", self.constant, self.draw)
    }

    fn stuck(&self, difference: u32, draws: &str) -> Error {
        let frame = self.stream.as_ref().and_then(|stream| stream.last());
        let (address, at) = frame.map_or((0, 0), |frame| (frame.address, frame.at));
        Error::Submitted(format!(
            "neither stream can go on: the constant command buffer at {address:#x} waits at \
             word {at} for a difference below {difference}, and the draw stream {draws} ({})",
            self.counters()
        ))
    }

    /// Runs the next packet. One that waits or fails stays the next one.
    fn step(&mut self, memory: &dyn GuestAccess) -> Result<Step, Error> {
        let Some(stream) = &mut self.stream else {
            return Ok(Step::Ended);
        };
        while stream.pop_if(|top| top.at == top.words.len()).is_some() {}
        let depth = stream.len();
        let Some(frame) = stream.last_mut() else {
            return Ok(Step::Ended);
        };
        let (address, at) = (frame.address, frame.at);
        let stop = |reason: String| {
            let packet = Error::command(at, reason);
            Error::Submitted(format!("constant command buffer at {address:#x}: {packet}"))
        };
        let packet = match pm4::packets(&frame.words[at..]).next() {
            Some(Ok((_, packet))) => packet,
            Some(Err(Error::Command { reason, .. })) => return Err(stop(reason)),
            Some(Err(other)) => return Err(stop(other.to_string())),
            None => return Ok(Step::Ended),
        };
        let (opcode, body) = match packet {
            Packet::Filler => {
                frame.at += 1;
                return Ok(Step::Ran);
            }
            Packet::Operation {
                opcode,
                predicated: false,
                compute: false,
                body,
            } => (opcode, body),
            other => return Err(stop(format!("{} is not run there", pm4::describe(&other)))),
        };
        let next = at + packet.size();
        let mut inner = None;
        let ran = match opcode {
            NOP => Ok(()),
            WRITE_CONSTANT_RAM => self.ram.write(body),
            DUMP_CONSTANT_RAM => self.ram.dump(body, memory),
            LOAD_CONSTANT_RAM => self.ram.load(body, memory),
            INCREMENT_CONSTANT_COUNTER => {
                exactly(body).map(|[_dummy]: [u32; 1]| self.constant += 1)
            }
            WAIT_ON_DRAW_COUNTER_DIFFERENCE => {
                let [difference] = exactly(body).map_err(stop)?;
                if self.constant - self.draw >= u64::from(difference) {
                    return Ok(Step::Waits(difference));
                }
                Ok(())
            }
            INDIRECT_BUFFER_CONSTANT if depth > NESTING_LIMIT as usize => {
                Err("constant indirect buffers nest too deep".to_owned())
            }
            INDIRECT_BUFFER_CONSTANT => indirect(body, memory).map(|found| inner = Some(found)),
            _ => Err(format!("{} is not run there", pm4::describe(&packet))),
        };
        ran.map_err(stop)?;
        frame.at = next;
        if let Some((address, words)) = inner {
            let at = 0;
            stream.push(Frame { address, words, at });
        }
        Ok(Step::Ran)
    }
}
