//! A draw's registers. What a draw uses and can't be drawn is refused with its register and
//! value. **So is a register the draw uses whose value after a clear isn't settled:** that is
//! decided by where it is read. Only state that the draw itself turns on reads a register.

use super::refuse;
use crate::constants::gfx10::{SHADER_COUNT, USER_CONFIG_COUNT};
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::services::gfx10::State;

#[derive(Clone, Copy)]
pub(super) struct Reader<'a>(pub &'a State);

impl Reader<'_> {
    /// A context register's value.
    pub fn get(&self, register: usize) -> Result<u32, Error> {
        match self.0.context(register) {
            Some(value) => Ok(value),
            None => refuse(format!(
                "a draw that uses context register {register:#x}, whose value after a clear \
                 is not settled"
            )),
        }
    }

    pub fn float(&self, register: usize) -> Result<f32, Error> {
        self.get(register).map(f32::from_bits)
    }

    /// A context register's value, when it has none but these bits.
    pub fn only(&self, register: usize, bits: u32, what: &str) -> Result<u32, Error> {
        let value = self.get(register)?;
        match value & !bits {
            0 => Ok(value),
            _ => refuse(format!(
                "{what}: context register {register:#x} is {value:#x}"
            )),
        }
    }

    /// Checks that a context register has this value.
    pub fn equals(&self, register: usize, wanted: u32, what: &str) -> Result<(), Error> {
        match self.get(register)? {
            value if value == wanted => Ok(()),
            value => refuse(format!(
                "{what}: context register {register:#x} is {value:#x}, not {wanted:#x}"
            )),
        }
    }

    /// The address in two context registers: bits 8 to 39, then bits 40 to 47.
    pub fn address(&self, low: usize, high: usize) -> Result<u64, Error> {
        Ok(address(self.get(low)?, self.get(high)?))
    }

    /// Refuses a draw with a register set that nothing here knows about.
    pub fn check_known(&self) -> Result<(), Error> {
        let known = |list: &[(usize, usize)], register: &usize| {
            list.iter()
                .any(|(first, last)| (*first..=*last).contains(register))
        };
        let unknown = |register: &usize| !known(&CONTEXT_KNOWN, register);
        if let Some(register) = self.0.changed().find(unknown) {
            let value = self.0.context(register).unwrap_or(0);
            return refuse(format!(
                "a draw with context register {register:#x} set to {value:#x}"
            ));
        }
        let set = |register: &usize| {
            self.0.user_config(*register) != 0 && !known(&USER_CONFIG_KNOWN, register)
        };
        if let Some(register) = (0..USER_CONFIG_COUNT).find(set) {
            let value = self.0.user_config(register);
            return refuse(format!(
                "a draw with user-config register {register:#x} set to {value:#x}"
            ));
        }
        let set =
            |register: &usize| self.0.shader(*register) != 0 && !known(&SHADER_KNOWN, register);
        if let Some(register) = (0..SHADER_COMPUTE.min(SHADER_COUNT)).find(set) {
            let value = self.0.shader(register);
            return refuse(format!(
                "a draw with shader register {register:#x} set to {value:#x}"
            ));
        }
        Ok(())
    }
}

pub(super) fn address(low: u32, high: u32) -> u64 {
    u64::from(low) << 8 | u64::from(high & 0xff) << 40
}
