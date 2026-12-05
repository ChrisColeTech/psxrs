//! The gfx10 registers, in three banks, with the index and instance state.
//!
//! **A context-state packet clears, saves or restores the context bank only.** The shader bank
//! (program addresses and user data) and the user-config bank keep what was written. So a
//! program bound before a push, a clear or a pop is still bound after it, while the context
//! registers that say what a pixel program exports are not. One context can be saved at a time.
//! reference-matched: rps5e `ps5gpu/src/render/regfile.rs:277-300` and AnyPS5
//! `Execution/include/QueueState.hpp:307-321`, `Pm4.cpp` `ApplyContextState`. rps5e ignores a
//! second push and a pop with nothing saved; AnyPS5 stops, as here.
//!
//! A register that the references clear to different values has no value until it is written.

use os::GuestAccess;

use crate::constants::gfx10::*;
use crate::model::Error;
use crate::model::gfx10::{Bank, Command, ContextOperation};

const DEFAULTS: &str = include_str!("../../../data/gfx10_context_defaults.tsv");
const SCISSORS: usize = 0x94;
const VIEWPORTS: usize = 0x10f;

type Context = Vec<Option<u32>>;

#[derive(Clone)]
pub struct State {
    cleared: Context,
    context: Context,
    saved: Option<Context>,
    shader: Vec<u32>,
    user_config: Vec<u32>,
    pub index_base: u64,
    pub instances: u32,
    pub bases: super::indirect::Bases,
}

fn set(context: &mut Context, first: usize, values: &[u32]) -> Result<(), Error> {
    let end = first + values.len();
    let target = context
        .get_mut(first..end)
        .ok_or_else(|| Error::Request(format!("gfx10_context_defaults.tsv: row {first:#x}")))?;
    for (register, value) in target.iter_mut().zip(values) {
        *register = Some(*value);
    }
    Ok(())
}

/// The context as a clear leaves it.
fn cleared() -> Result<Context, Error> {
    let mut context = vec![Some(0); CONTEXT_COUNT];
    let bad = |error: std::num::ParseIntError| {
        Error::Request(format!("gfx10_context_defaults.tsv: {error}"))
    };
    for row in DEFAULTS.lines().filter(|row| !row.starts_with('#')) {
        let Some((first, values)) = row.split_once('\t') else {
            continue;
        };
        let first = usize::from_str_radix(first, 16).map_err(bad)?;
        let values = values.split_ascii_whitespace();
        let values: Result<Vec<u32>, _> =
            values.map(|value| u32::from_str_radix(value, 16)).collect();
        set(&mut context, first, &values.map_err(bad)?)?;
    }
    for index in 0..16 {
        let scissor = [0x8000_0000, 0x4000_4000];
        set(&mut context, SCISSORS + 2 * index, &scissor)?;
        let one = 1f32.to_bits();
        let viewport = [one, 0, one, 0, one, 0];
        set(&mut context, VIEWPORTS + 6 * index, &viewport)?;
    }
    for register in UNSETTLED {
        context[register] = None;
    }
    Ok(context)
}

impl State {
    pub fn new() -> Result<Self, Error> {
        let cleared = cleared()?;
        Ok(Self {
            context: cleared.clone(),
            cleared,
            saved: None,
            shader: vec![0; SHADER_COUNT],
            user_config: vec![0; USER_CONFIG_COUNT],
            index_base: 0,
            instances: 1,
            bases: Default::default(),
        })
    }

    /// A context register; `None` when it is outside the bank, or its value is not known.
    pub fn context(&self, register: usize) -> Option<u32> {
        self.context.get(register).copied().flatten()
    }

    /// The context registers that are not as a clear leaves them.
    pub fn changed(&self) -> impl Iterator<Item = usize> {
        let pairs = self.context.iter().zip(&self.cleared).enumerate();
        pairs
            .filter(|(_, (now, cleared))| now != cleared)
            .map(|(register, _)| register)
    }

    pub fn shader(&self, register: usize) -> u32 {
        self.shader.get(register).copied().unwrap_or(0)
    }

    pub fn user_config(&self, register: usize) -> u32 {
        self.user_config.get(register).copied().unwrap_or(0)
    }

    /// Runs a command that only changes this state, reading its register table if it has one.
    /// Answers whether it was one; any other command has changed nothing.
    pub fn apply(
        &mut self,
        command: &Command<'_>,
        memory: &dyn GuestAccess,
    ) -> Result<bool, String> {
        match *command {
            Command::ContextState(operation) => self.context_state(operation)?,
            Command::Registers {
                bank,
                first,
                values,
            } => {
                for (register, value) in (first..).zip(values) {
                    self.write(bank, register, *value)?;
                }
            }
            Command::Table {
                bank,
                address,
                count,
            } => self.table(bank, address, count, memory)?,
            Command::IndexBase(address) => self.index_base = address,
            // No instances draws one, as in rps5e.
            Command::Instances(count) => self.instances = count.max(1),
            Command::IndexCount(_) | Command::IndirectBase { .. } => self.bases.take(command),
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn context_state(&mut self, operation: ContextOperation) -> Result<(), String> {
        use ContextOperation::{Clear, Pop, Push, PushClear};
        if matches!(operation, Push | PushClear) {
            if self.saved.is_some() {
                return Err("a context push while one is already saved".to_owned());
            }
            self.saved = Some(self.context.clone());
        }
        match operation {
            Clear | PushClear => self.context.clone_from(&self.cleared),
            Push => {}
            Pop => {
                self.context = self
                    .saved
                    .take()
                    .ok_or_else(|| "a context pop with none saved".to_owned())?;
            }
        }
        Ok(())
    }

    pub(super) fn write(&mut self, bank: Bank, register: u32, value: u32) -> Result<(), String> {
        let at = register as usize;
        let written = match bank {
            Bank::Context => self.context.get_mut(at).map(|old| *old = Some(value)),
            Bank::Shader => self.shader.get_mut(at).map(|old| *old = value),
            Bank::UserConfig => self.user_config.get_mut(at).map(|old| *old = value),
        };
        written.ok_or_else(|| format!("{bank:?} register {register:#x} is outside its bank"))
    }

    /// A pair whose register is all ones is an empty entry (both references).
    fn table(
        &mut self,
        bank: Bank,
        address: u64,
        count: u32,
        memory: &dyn GuestAccess,
    ) -> Result<(), String> {
        let mut bytes = vec![0; count as usize * 8];
        if !bytes.is_empty() {
            let read = memory.read(address, &mut bytes);
            read.map_err(|error| format!("a register table at {address:#x}: {error}"))?;
        }
        for pair in bytes.as_chunks::<8>().0 {
            let pair = u64::from_le_bytes(*pair);
            let (register, value) = (pair as u32, (pair >> 32) as u32);
            if register != u32::MAX {
                self.write(bank, register & !SELECTOR, value)?;
            }
        }
        Ok(())
    }
}
