//! Submitted command buffers: read from guest memory and run through the executor.

use os::{CommandBuffer, GraphicsEvent, GuestAccess};

use super::executor::Renderer;
use super::flushes::Flush;
use super::host::Host;
use super::measured::{self, Span, spent};
use super::phases::{Phase, timed};
use super::programs;
use crate::constants::registers::{PIXEL_PROGRAM, VERTEX_PROGRAM};
use crate::constants::{DRAW_SURVEY_ENV, FRAME_DUMP_LIMIT, FRAME_DUMP_SUBMITS_ENV};
use crate::formats::pm4;
use crate::model::{Draw, Error, Registers, color_state, draw_state};
use std::sync::atomic::Ordering;

/// What the survey adds to a refused draw: its colour output state and its programs' hashes.
fn surveyed(registers: &Registers, memory: &dyn GuestAccess) -> String {
    let hash = |base: u32| {
        let address = draw_state::stage_program(registers, base).address;
        match programs::load(address, memory) {
            Ok(program) => format!("{:016x}", program.hash),
            Err(error) => format!("unknown ({error})"),
        }
    };
    let (vertex, pixel) = (hash(VERTEX_PROGRAM), hash(PIXEL_PROGRAM));
    let state = color_state::describe(registers);
    format!("{state}; vertex program {vertex}, pixel program {pixel}")
}

#[cfg(test)]
#[path = "tests/overlap_carry.rs"]
mod overlap_carry;
#[cfg(test)]
#[path = "tests/overlap_executor.rs"]
mod overlap_executor;

/// The device renderer, with what the draw used added to a refusal.
struct Describing<'a>(&'a mut dyn Renderer);

impl Renderer for Describing<'_> {
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let drawn = self.0.draw(registers, draw, memory).map_err(|error| {
            let used = draw_state::describe(registers, draw);
            Error::Submitted(format!("{error} (the draw: {used})"))
        });
        match drawn {
            // A developer's survey of what a frame needs: the refusal is printed, the draw is
            // left out, and the run goes on to the next one.
            Err(error) if std::env::var_os(DRAW_SURVEY_ENV).is_some() => {
                eprintln!("draw survey: {error}; {}", surveyed(registers, memory));
                Ok(())
            }
            other => other,
        }
    }

    /// The survey leaves out refused draws only: a batch that fails still stops the run.
    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.0.finish(why)
    }

    fn dispatch(
        &mut self,
        registers: &Registers,
        dispatch: &crate::model::Dispatch,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        self.0.dispatch(registers, dispatch, memory)
    }

    fn dispatches_done(&mut self) -> Result<(), Error> {
        self.0.dispatches_done()
    }

    fn after_dispatches(&mut self, write: super::executor::QueuedWrite) -> Result<bool, Error> {
        self.0.after_dispatches(write)
    }

    fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        self.0.queued_word(address)
    }

    fn device_writes(&self) -> Option<std::sync::Arc<dyn super::executor::DeviceWrites>> {
        self.0.device_writes()
    }

    fn send(&mut self, why: Flush) -> Result<Option<super::completion::Done>, Error> {
        self.0.send(why)
    }

    fn end_buffer(&mut self) -> Result<(), Error> {
        self.0.end_buffer()
    }

    fn guest_wrote(&mut self, written: Option<(u64, u64)>) {
        self.0.guest_wrote(written);
    }

    fn guest_writing(&mut self, written: Option<(u64, u64)>) -> Result<(), Error> {
        self.0.guest_writing(written)
    }

    fn gds_write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Error> {
        self.0.gds_write(offset, bytes)
    }

    fn gds_read(&mut self, offset: u64, bytes: &mut [u8]) -> Result<(), Error> {
        self.0.gds_read(offset, bytes)
    }

    fn reads_done(&mut self, why: &'static str) -> Result<(), Error> {
        self.0.reads_done(why)
    }
}

/// The first submission whose drawn targets a frame dump writes (`FRAME_DUMP_SUBMITS_ENV`).
fn first_dumped() -> u64 {
    let setting = std::env::var(FRAME_DUMP_SUBMITS_ENV).ok();
    setting.and_then(|first| first.parse().ok()).unwrap_or(0)
}

fn read(buffer: &CommandBuffer, memory: &dyn GuestAccess) -> Result<Vec<u32>, Error> {
    let mut bytes = vec![0u8; buffer.bytes as usize];
    memory
        .read(buffer.address, &mut bytes)
        .map_err(|error| Error::Guest(error.to_string()))?;
    pm4::words(&bytes)
}

/// A constant command buffer's words; none for one that is not there.
fn read_constants(buffer: &CommandBuffer, memory: &dyn GuestAccess) -> Result<Vec<u32>, Error> {
    let address = buffer.address;
    if !address.is_multiple_of(4) {
        let reason = format!("the constant command buffer's address {address:#x} is unaligned");
        return Err(Error::Submitted(reason));
    }
    match buffer.bytes {
        0 => Ok(Vec::new()),
        _ => read(buffer, memory)
            .map_err(|error| Error::Submitted(format!("constant buffer at {address:#x}: {error}"))),
    }
}

impl Host {
    pub(super) fn run_buffers(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, Error> {
        let mut executor = self.executor()?;
        let mut renderer = timed(Phase::Waits, || self.renderer())?;
        let _queue = self.lock()?;
        let _measured = measured::submit();
        for (index, (draw, constant)) in buffers.iter().enumerate() {
            let named = |error: Error| {
                let address = draw.address;
                Error::Submitted(format!(
                    "draw command buffer {index} at {address:#x}: {error}"
                ))
            };
            let constants = spent(Span::CommandReads, || read_constants(constant, memory));
            let constants = constants.map_err(named)?;
            let words = spent(Span::CommandReads, || read(draw, memory))?;
            let pair = ((constant.address, constants), index + 1 < buffers.len());
            let ran = spent(Span::Packets, || {
                executor.run_one(&words, pair, memory, &mut Describing(&mut *renderer))
            });
            if ran.is_err() {
                for line in executor.take_remaining(memory) {
                    eprintln!("not run: {line}");
                }
            }
            ran.map_err(named)?;
        }
        let submit = self.submits.fetch_add(1, Ordering::Relaxed);
        if let Some(folder) = &self.frame_dump
            && submit
                .checked_sub(first_dumped())
                .is_some_and(|past| past < FRAME_DUMP_LIMIT)
        {
            renderer.dump_targets(folder, submit)?;
        }
        Ok(executor.take_events())
    }

    pub(super) fn run_words(&self, words: &[u32], memory: &dyn GuestAccess) -> Result<(), Error> {
        let mut executor = self.executor()?;
        let mut renderer = self.renderer()?;
        let _queue = self.lock()?;
        executor.run(words, memory, &mut Describing(&mut *renderer))?;
        // The driver's packets are done at the call; their interrupts go with the next submit.
        executor.land_keeping(memory)
    }
}
