//! The commands that do something outside the GPU's own state: memory writes, releases, waits,
//! and the display's safe-buffer wait and flip, which happen at their place in the buffer.
//! **A draw is refused by name until slice A5.**

use std::time::{Duration, Instant};

use os::{GuestAccess, RegistryError};

use super::Outside;
use crate::constants::gfx10::WAIT_LIMIT;
use crate::model::gfx10::Command;

fn failed(error: RegistryError) -> String {
    error.to_string()
}

pub(super) fn run(command: &Command<'_>, outside: Outside<'_>) -> Result<(), String> {
    let Outside { display, memory } = outside;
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
        Command::Draw { .. } => Err("a gfx10 draw is not executed yet".to_owned()),
        // The state takes these before this is reached.
        Command::ContextState(_)
        | Command::Registers { .. }
        | Command::Table { .. }
        | Command::IndexBase(_)
        | Command::Instances(_) => Err(format!("{command:x?} reached the effects")),
    }
}

/// Waits until the value at `address` meets `met`, polling guest memory as the gfx7 wait does.
fn wait(
    memory: &dyn GuestAccess,
    address: u64,
    wide: bool,
    limit: Duration,
    met: impl Fn(u64) -> bool,
) -> Result<(), String> {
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
            ));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
