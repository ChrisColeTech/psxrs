//! The index state packets and the three draw packets.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pm4_cmds.h:258-335` (index type: bits 0-1
//! the width, bits 2-3 a byte swap; index base; buffer size; instance count; the draw bodies),
//! `liverpool.cpp:413-468, 578-594` (what each sets before the draw).

use super::Executor;
use crate::constants::opcodes::*;
use crate::constants::registers::SHADER_REGISTER_BASE;
use crate::model::{Draw, Indices};
use os::GuestAccess;

#[cfg(test)]
#[path = "tests/dispatch_cost.rs"]
mod dispatch_cost;

fn word(body: &[u32], index: usize) -> Result<u32, String> {
    body.get(index)
        .copied()
        .ok_or_else(|| format!("the packet has {} words, word {index} is read", body.len()))
}

impl Executor {
    pub(super) fn index_state(&mut self, opcode: u8, body: &[u32]) -> Result<(), String> {
        let first = word(body, 0)?;
        match opcode {
            INDEX_TYPE => {
                self.index_wide = match first {
                    0 => false,
                    1 => true,
                    other => return Err(format!("index type word {other:#x}")),
                };
            }
            INDEX_BASE => self.index_base = u64::from(first) | u64::from(word(body, 1)?) << 32,
            NUM_INSTANCES => self.instances = first,
            // The bound index buffer's length: draws carry their own counts.
            _ => {}
        }
        Ok(())
    }

    pub(super) fn draw(
        &mut self,
        opcode: u8,
        predicated: bool,
        body: &[u32],
    ) -> Result<Draw, String> {
        if predicated {
            return Err("a predicated draw".to_owned());
        }
        let wide = self.index_wide;
        let (indices, count) = match opcode {
            DRAW_INDEX_AUTO => (Indices::Generated, word(body, 0)?),
            DRAW_INDEX_2 => {
                self.index_base = u64::from(word(body, 1)?) | u64::from(word(body, 2)?) << 32;
                let address = self.index_base;
                let first = 0;
                (
                    Indices::Buffer {
                        address,
                        wide,
                        first,
                    },
                    word(body, 3)?,
                )
            }
            _ => {
                let (address, first) = (self.index_base, word(body, 1)?);
                (
                    Indices::Buffer {
                        address,
                        wide,
                        first,
                    },
                    word(body, 2)?,
                )
            }
        };
        // An instance count of zero draws one instance.
        let instances = self.instances.max(1);
        Ok(Draw {
            indices,
            count,
            instances,
        })
    }

    /// `SET_BASE`: where the indirect draws' arguments are read (`liverpool.cpp:700-704`).
    pub(super) fn set_base(&mut self, body: &[u32]) -> Result<(), String> {
        let [word1, low, high, ..] = body else {
            return Err(format!(
                "SetBase has {} words, fewer than three",
                body.len()
            ));
        };
        let kind = word1 & 0xf;
        if kind != 1 {
            return Err(format!(
                "SetBase names base kind {kind}, not a draw's indirect arguments"
            ));
        }
        self.indirect_base = u64::from(*low) | (u64::from(*high & 0xffff) << 32);
        Ok(())
    }

    /// `DRAW_INDIRECT`/`DRAW_INDEX_INDIRECT`: the arguments at the base plus the packet's byte
    /// offset, and the base vertex/first instance written into the stage's user-data SGPRs as
    /// the command processor does (`liverpool.cpp:515-535`). `None` when it draws nothing.
    /// reference-matched: `pm4_cmds.h:1054-1060` (the 4-word arguments), `:1123-1130` (the
    /// indexed 5), `gnm_draws2.rs` (`sgpr`: the register is the stage's offset plus the word).
    pub(super) fn indirect_draw(
        &mut self,
        opcode: u8,
        body: &[u32],
        memory: &dyn GuestAccess,
    ) -> Result<Option<Draw>, String> {
        if self.indirect_base == 0 {
            return Err("an indirect draw before its SetBase".to_owned());
        }
        let (offset, vertex_register, instance_register) = (
            word(body, 0)?,
            word(body, 1)? & 0xffff,
            word(body, 2)? & 0xffff,
        );
        let indexed = opcode == DRAW_INDEX_INDIRECT;
        let mut bytes = vec![0u8; if indexed { 20 } else { 16 }];
        memory
            .read(self.indirect_base + u64::from(offset), &mut bytes)
            .map_err(|error| error.to_string())?;
        let args: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| u32::from_le_bytes(*word))
            .collect();
        let (count, instances) = (args[0], args[1]);
        let (first, base_vertex, first_instance) = match indexed {
            true => (args[2], args[3], args[4]),
            false => (0, args[2], args[3]),
        };
        self.indirect_register(vertex_register, base_vertex, "base vertex")?;
        self.indirect_register(instance_register, first_instance, "first instance")?;
        if count == 0 || instances == 0 {
            crate::services::measured::dispatch_cost::zero(opcode);
            return Ok(None);
        }
        let indices = match indexed {
            true => Indices::Buffer {
                address: self.index_base,
                wide: self.index_wide,
                first,
            },
            false => Indices::Generated,
        };
        Ok(Some(Draw {
            indices,
            count,
            instances,
        }))
    }

    fn indirect_register(&mut self, register: u32, value: u32, what: &str) -> Result<(), String> {
        if register == 0 {
            return match value {
                0 => Ok(()),
                _ => Err(format!(
                    "an indirect {what} of {value} with no register to hold it"
                )),
            };
        }
        let leaves = || format!("an indirect {what} register {register:#x} leaves the file");
        let address = SHADER_REGISTER_BASE
            .checked_add(register)
            .ok_or_else(leaves)?;
        self.registers.write(address, &[value]).ok_or_else(leaves)
    }
}
