//! Guest setjmp-family state without host stack unwinding.

use std::collections::BTreeMap;

use crate::{Cpu, Gpr};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JumpError {
    InvalidContext(u64),
    StaleContext(u64),
    WrongOwner { expected: u64, actual: u64 },
}

impl std::fmt::Display for JumpError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidContext(env) => write!(output, "invalid_longjmp_context_0x{env:x}"),
            Self::StaleContext(env) => write!(output, "stale_longjmp_context_0x{env:x}"),
            Self::WrongOwner { expected, actual } => {
                write!(
                    output,
                    "wrong_longjmp_owner_expected_0x{expected:x}_actual_0x{actual:x}"
                )
            }
        }
    }
}

impl std::error::Error for JumpError {}

#[derive(Clone)]
struct JumpContext {
    cpu: Cpu,
    owner: u64,
    generation: u64,
    resume_pc: u64,
    restore_signal_mask: bool,
    active: bool,
}

#[derive(Default)]
pub struct JumpContexts {
    contexts: BTreeMap<u64, JumpContext>,
}

impl JumpContexts {
    pub fn setjmp(&mut self, env: u64, owner: u64, resume_pc: u64, cpu: &Cpu) {
        self.save(env, owner, resume_pc, cpu, false);
    }

    pub fn sigsetjmp(&mut self, env: u64, owner: u64, resume_pc: u64, cpu: &Cpu, save_mask: bool) {
        self.save(env, owner, resume_pc, cpu, save_mask);
    }

    pub fn longjmp(
        &self,
        env: u64,
        owner: u64,
        value: u64,
        cpu: &mut Cpu,
    ) -> Result<(), JumpError> {
        let context = self
            .contexts
            .get(&env)
            .ok_or(JumpError::InvalidContext(env))?;
        if !context.active || context.generation != cpu.frame_generation {
            return Err(JumpError::StaleContext(env));
        }
        if context.owner != owner {
            return Err(JumpError::WrongOwner {
                expected: context.owner,
                actual: owner,
            });
        }
        let current_mask = cpu.signal_mask;
        *cpu = context.cpu.clone();
        if !context.restore_signal_mask {
            cpu.signal_mask = current_mask;
        }
        cpu.gpr[Gpr::Rax as usize] = if value == 0 { 1 } else { value };
        cpu.resume_owner = context.owner;
        cpu.resume_pc = context.resume_pc;
        Ok(())
    }

    pub fn siglongjmp(
        &self,
        env: u64,
        owner: u64,
        value: u64,
        cpu: &mut Cpu,
    ) -> Result<(), JumpError> {
        self.longjmp(env, owner, value, cpu)
    }

    pub fn invalidate_owner(&mut self, owner: u64) {
        for context in self
            .contexts
            .values_mut()
            .filter(|context| context.owner == owner)
        {
            context.active = false;
        }
    }

    fn save(&mut self, env: u64, owner: u64, resume_pc: u64, cpu: &Cpu, restore_signal_mask: bool) {
        self.contexts.insert(
            env,
            JumpContext {
                cpu: cpu.clone(),
                owner,
                generation: cpu.frame_generation,
                resume_pc,
                restore_signal_mask,
                active: true,
            },
        );
    }
}
