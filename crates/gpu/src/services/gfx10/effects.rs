//! The commands that do something outside the GPU's own state: memory writes, releases, waits,
//! and the display's safe-buffer wait and flip, which happen at their place in the buffer.
//! Every draw before a release, a wait, a safe-buffer wait or a flip has finished on the
//! device by then: each finishes the open batch first.

use std::time::{Duration, Instant};

use os::{GuestAccess, RegistryError};

use super::{Outside, device};
use crate::constants::gfx10::WAIT_LIMIT;
use crate::model::Error;
use crate::model::gfx10::{Command, DmaSource};
use crate::services::flushes::Flush;

fn failed(error: RegistryError) -> Error {
    error.into()
}

/// Why the draws recorded before `command` must be finished when it runs, if they must: as on
/// the PS4, a release says that they are done, a wait may be for them, and a safe-buffer wait
/// and a flip are about what they drew. A write to memory says nothing about them, and no
/// recorded draw reads guest memory, so it finishes nothing (`docs/waves/BATCH.md`).
fn needs_draws_done(command: &Command<'_>) -> Option<Flush> {
    match command {
        Command::Release { .. } => Some(Flush::EndOfPipe),
        Command::Wait { .. } | Command::WaitSafe { .. } => Some(Flush::Wait),
        Command::Flip { .. } => Some(Flush::TargetShown),
        _ => None,
    }
}

pub(super) fn run(command: &Command<'_>, outside: Outside<'_>) -> Result<(), Error> {
    let Outside {
        display, memory, ..
    } = outside;
    if let Some(why) = needs_draws_done(command) {
        device::finish(outside.source, why)?;
    }
    match *command {
        Command::Nothing | Command::Ordering => Ok(()),
        Command::WaitSafe { port, buffer } => display.wait_safe(port, buffer).map_err(failed),
        Command::Flip {
            port,
            buffer,
            mode,
            argument,
        } => display.flip(port, buffer, mode, argument).map_err(failed),
        Command::Write { address, values } => {
            let bytes: Vec<u8> = values.iter().flat_map(|word| word.to_le_bytes()).collect();
            memory.write(address, &bytes).map_err(failed)
        }
        Command::Dma {
            source,
            destination,
            bytes,
        } => dma(memory, source, destination, bytes),
        Command::Release { bytes: 0, .. } => Ok(()),
        Command::Release {
            address,
            value,
            bytes,
        } => {
            let value = value.to_le_bytes();
            memory.write(address, &value[..bytes]).map_err(failed)
        }
        Command::Wait {
            address,
            function,
            reference,
            mask,
            wide,
        } => wait(memory, address, wide, WAIT_LIMIT, |value| {
            let value = value & mask;
            match function {
                0 => true,
                1 => value < reference,
                2 => value <= reference,
                3 => value == reference,
                4 => value != reference,
                5 => value >= reference,
                _ => value > reference,
            }
        }),
        // The state, the draws and the parser (`flow`) take these before this is reached.
        Command::Draw { .. }
        | Command::ContextState(_)
        | Command::Registers { .. }
        | Command::Table { .. }
        | Command::IndexBase(_)
        | Command::Instances(_)
        | Command::Jump { .. }
        | Command::Skip { .. }
        | Command::Rewind { .. }
        | Command::IndexCount(_)
        | Command::IndirectBase { .. }
        | Command::DrawListed { .. }
        | Command::DrawIndirect { .. }
        | Command::Dispatch { .. }
        | Command::DispatchIndirect { .. } => {
            Err(format!("{command:x?} reached the effects").into())
        }
    }
}

/// A `DMA_DATA`: the bytes are read whole, then written, so an overlapping copy moves what was
/// there before it. A fill repeats its value's four bytes. A prefetch reads its source (which
/// must be memory this queue may use) and writes nothing.
fn dma(
    memory: &dyn GuestAccess,
    source: DmaSource,
    destination: Option<u64>,
    bytes: u32,
) -> Result<(), Error> {
    let length = bytes as usize;
    if length == 0 {
        return Ok(());
    }
    let data = match source {
        DmaSource::Fill(value) => value
            .to_le_bytes()
            .into_iter()
            .cycle()
            .take(length)
            .collect(),
        DmaSource::Memory(address) => {
            let mut data = vec![0; length];
            memory.read(address, &mut data).map_err(failed)?;
            data
        }
    };
    match destination {
        Some(address) => memory.write(address, &data).map_err(failed),
        None => Ok(()),
    }
}

/// Waits until the value at `address` meets `met`, polling guest memory as the gfx7 wait does.
pub(super) fn wait(
    memory: &dyn GuestAccess,
    address: u64,
    wide: bool,
    limit: Duration,
    met: impl Fn(u64) -> bool,
) -> Result<(), Error> {
    let started = Instant::now();
    loop {
        let mut bytes = [0; 8];
        let size = if wide { 8 } else { 4 };
        memory.read(address, &mut bytes[..size]).map_err(failed)?;
        let value = u64::from_le_bytes(bytes);
        if met(value) {
            return Ok(());
        }
        if started.elapsed() > limit {
            return Err(format!(
                "a wait on {address:#x} was not met in {} s; the value is {value:#x}",
                limit.as_secs()
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
