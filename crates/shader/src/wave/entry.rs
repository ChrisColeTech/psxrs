//! A gfx7 compute wave's entry state from `COMPUTE_PGM_RSRC2` and the group size: which SGPRs
//! hold the user data and the group numbers, which VGPRs the thread numbers, the group's LDS,
//! and how the group is cut into waves.
//!
//! reference-matched: shadPS4 `video_core/amdgpu/regs_shader.h:169-222` (`ComputeProgram`:
//! `num_user_regs`, `tgid_enable`, `tg_size_enable`, `tigid_comp_count`, `lds_dwords` in
//! 128-dword blocks); the waves of a group hold its threads in x-then-y-then-z order, 64 each.

use crate::constants::wave::{
    LDS_BLOCK_BYTES, RSRC2_GROUP_ID_SHIFT, RSRC2_GROUP_SIZE, RSRC2_LDS_MASK, RSRC2_LDS_SHIFT,
    RSRC2_SCRATCH, RSRC2_THREAD_IDS_MASK, RSRC2_THREAD_IDS_SHIFT, RSRC2_TRAP, RSRC2_USER_MASK,
    RSRC2_USER_SHIFT, WAVE_LANES,
};
use crate::model::{Error, Generation};

const FIELD: &str = "compute entry state";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WaveEntry {
    /// SGPRs 0.. hold this many user-data words.
    pub user_sgprs: u32,
    /// Which of the group's x, y and z numbers follow the user data, with no gap.
    pub group_ids: [bool; 3],
    /// How many of the thread's x, y and z numbers are in v0 to v2.
    pub thread_ids: u32,
    /// The group's LDS.
    pub lds_bytes: u32,
    /// The group's threads per axis.
    pub group: [u32; 3],
}

fn refused(reason: String) -> Error {
    Error::decode(Generation::Gfx7, 0, FIELD, reason)
}

impl WaveEntry {
    /// Refuses by name what the model has no rule for: scratch memory, a trap handler and the
    /// group-size SGPR.
    pub fn of(resources: u32, group: [u32; 3]) -> Result<Self, Error> {
        let named = [
            (RSRC2_SCRATCH, "scratch memory"),
            (RSRC2_TRAP, "a trap handler"),
            (RSRC2_GROUP_SIZE, "the group-size SGPR"),
        ];
        if let Some((_, what)) = named.iter().find(|(bit, _)| resources & bit != 0) {
            return Err(refused(format!("0x{resources:08x}: {what} has no rule")));
        }
        let thread_ids = (resources >> RSRC2_THREAD_IDS_SHIFT & RSRC2_THREAD_IDS_MASK) + 1;
        if thread_ids > 3 {
            return Err(refused(format!("0x{resources:08x}: thread number count 3")));
        }
        let threads: u32 = group.iter().product();
        if threads == 0 || group.contains(&0) {
            return Err(refused(format!("a group of {group:?} threads")));
        }
        Ok(Self {
            user_sgprs: resources >> RSRC2_USER_SHIFT & RSRC2_USER_MASK,
            group_ids: [0, 1, 2].map(|axis| resources >> (RSRC2_GROUP_ID_SHIFT + axis) & 1 != 0),
            thread_ids,
            lds_bytes: (resources >> RSRC2_LDS_SHIFT & RSRC2_LDS_MASK) * LDS_BLOCK_BYTES,
            group,
        })
    }

    pub fn threads(&self) -> u32 {
        self.group.iter().product()
    }

    /// The waves a group needs: its threads, 64 to a wave, the last one partly empty.
    pub fn waves(&self) -> u32 {
        self.threads().div_ceil(WAVE_LANES)
    }

    /// The SGPR the first group number lands in.
    pub fn first_group_sgpr(&self) -> u32 {
        self.user_sgprs
    }
}
