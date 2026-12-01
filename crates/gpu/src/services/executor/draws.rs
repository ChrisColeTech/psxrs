//! The index state packets and the three draw packets.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pm4_cmds.h:258-335` (index type: bits 0-1
//! the width, bits 2-3 a byte swap; index base; buffer size; instance count; the draw bodies),
//! `liverpool.cpp:413-468, 578-594` (what each sets before the draw).

use super::Executor;
use crate::constants::opcodes::*;
use crate::model::{Draw, Indices};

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
}
