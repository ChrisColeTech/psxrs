//! How the hardware starts a compute program's threads.

use super::{Error, Generation};
use crate::constants::{
    COMPUTE_ENTRY_BITS, COMPUTE_GROUP_ID_SHIFT, COMPUTE_SHARED_MASK, COMPUTE_SHARED_SHIFT,
    COMPUTE_THREAD_IDS_MASK, COMPUTE_THREAD_IDS_SHIFT, FIELD_COMPUTE_RESOURCES, FIELD_GROUP_SIZE,
    GFX10_GROUP_INVOCATIONS_LIMIT, GFX10_GROUP_SIZE_LIMIT, GROUP_INVOCATIONS_LIMIT,
    GROUP_SIZE_LIMIT, SHARED_BLOCK_DWORDS,
};

/// The registers a compute program starts with, from `COMPUTE_PGM_RSRC2`, and how its
/// dispatch counts.
///
/// **Whoever runs a dispatch must copy its words once, before it starts, and give every thread
/// that one copy.** `v_readfirstlane_b32`'s rule needs that. For a module that stores to
/// memory, the approval supplies that copy (`DispatchInputs::words`). A dispatch that stores
/// to its own tables is refused, because a later load from them would read the old copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DispatchEntry {
    /// Which of the group's x, y and z numbers are loaded. They are in the SGPRs after the
    /// user data, with no gap for one that isn't loaded.
    pub group_ids: [bool; 3],
    /// How many of the thread's x, y and z numbers inside its group are in v0 to v2.
    pub thread_ids: u8,
    /// Whether the dispatch's size is in threads (`USE_THREAD_DIMENSIONS`) and may end inside
    /// a group. The threads past its end don't run: the module compares each thread's number
    /// in the whole dispatch with three words the dispatch supplies
    /// (`ResourcePlan::thread_limits`).
    pub ends_inside_group: bool,
    /// The dwords of shared memory (LDS) the group has, in 128-dword blocks on both
    /// generations. gfx7's LDS instructions have their rule in the wave model (`wave::emit`);
    /// the checked translation has none for them and refuses them by name.
    pub shared_dwords: u32,
}

impl DispatchEntry {
    /// The entry state of a dispatch that ends with a whole group. Only the user-data count,
    /// the group numbers, the thread numbers and the shared memory have a rule; any other bit
    /// is refused.
    /// reference-matched: shadPS4 `video_core/amdgpu/regs_shader.h:169-222` (`lds_dwords`,
    /// bits 15-23 in 128-dword blocks, for the PS4's gfx7).
    pub fn of(generation: Generation, resources: u32) -> Result<Self, Error> {
        let refuse = |reason: &str| {
            let text = format!("0x{resources:08x}: {reason}");
            Err(Error::decode(generation, 0, FIELD_COMPUTE_RESOURCES, text))
        };
        let shared = COMPUTE_SHARED_MASK << COMPUTE_SHARED_SHIFT;
        if resources & !(COMPUTE_ENTRY_BITS | shared) != 0 {
            return refuse("scratch, traps, the group size word and exceptions have no rule");
        }
        let last = resources >> COMPUTE_THREAD_IDS_SHIFT & COMPUTE_THREAD_IDS_MASK;
        if last == COMPUTE_THREAD_IDS_MASK {
            return refuse("thread number count 3 is reserved");
        }
        Ok(Self {
            group_ids: [0, 1, 2].map(|axis| resources >> (COMPUTE_GROUP_ID_SHIFT + axis) & 1 != 0),
            thread_ids: last as u8 + 1,
            ends_inside_group: false,
            shared_dwords: ((resources & shared) >> COMPUTE_SHARED_SHIFT) * SHARED_BLOCK_DWORDS,
        })
    }
}

/// Checks a group against the limits every Vulkan device has. A dispatch is never split to
/// fit, because that isn't the same for a program whose threads share anything.
pub(crate) fn check_group(generation: Generation, size: [u32; 3]) -> Result<(), Error> {
    let refuse = |reason: String| {
        let [x, y, z] = size;
        let text = format!("{x} x {y} x {z}: {reason}");
        Err(Error::decode(generation, 0, FIELD_GROUP_SIZE, text))
    };
    let (axes, all) = match generation {
        Generation::Gfx7 => (GROUP_SIZE_LIMIT, GROUP_INVOCATIONS_LIMIT),
        Generation::Gfx10 => (GFX10_GROUP_SIZE_LIMIT, GFX10_GROUP_INVOCATIONS_LIMIT),
    };
    for (count, limit) in size.into_iter().zip(axes) {
        if count == 0 || count > limit {
            return refuse(format!(
                "{count} threads on an axis that takes 1 to {limit}"
            ));
        }
    }
    let threads: u32 = size.into_iter().product();
    if threads > all {
        return refuse(format!(
            "{threads} threads, {} over the {all} a group may have",
            threads - all
        ));
    }
    Ok(())
}
