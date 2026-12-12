//! The table's patches. First Light (CUSA00575 01.04) has the reference's frames-ahead sites, found
//! by their bytes: each site and each address is the reference's (Second Son 01.07, in brackets),
//! moved to where the same code and the same references are in First Light's eboot.

use super::{Patch, Platforms, Site};

/// Two frames in flight: on by default on the Mac; Windows switches it on for its own A/B.
pub const FRAMES_AHEAD: Patch = Patch {
    title: "CUSA00575",
    name: "frames ahead",
    sites: &[
        // [0x1f26e7 -> 0x1f270a] gfx_frame_submit's wait for the previous frame's label.
        Site {
            name: "frames-wait",
            offset: 0x23_9177,
            original: &[0x49, 0x8b, 0x9c, 0x24, 0x30, 0x01, 0x00, 0x00, 0xeb, 0x19],
            resume: Some(0x23_919a),
        },
        // [0x1f2808 -> 0x1f2941] the five ring allocators' slot switch.
        Site {
            name: "frames-rotate",
            offset: 0x23_92a8,
            original: &[
                0x49, 0x8b, 0x44, 0x24, 0x38, 0x49, 0x8b, 0x44, 0x24, 0x68, 0x41, 0x8b, 0x44, 0x24,
                0x50, 0x89,
            ],
            resume: Some(0x23_93e1),
        },
        // [0x196cb1] before the deferred frees of the new slot.
        Site {
            name: "frames-free",
            offset: 0x1c_5c41,
            original: &[
                0x49, 0x63, 0x4d, 0x08, 0xb8, 0x01, 0x00, 0x00, 0x00, 0xbb, 0x08, 0x00, 0x00, 0x00,
            ],
            resume: None,
        },
        // [0x3ee160] the late particle read, at the start of a frame.
        Site {
            name: "frames-particles",
            offset: 0x48_0c10,
            original: &[0x55, 0x48, 0x89, 0xe5, 0x53, 0x50, 0x48, 0x8b, 0x5f, 0x58],
            resume: None,
        },
        // [0x1695f4 -> 0x16962a] an object's GPU label wait (the particle manager's join).
        Site {
            name: "particle-join",
            offset: 0x18_de64,
            original: &[0x44, 0x8b, 0xb3, 0x88, 0x1b, 0x00, 0x00, 0x0f, 0x31],
            resume: Some(0x18_de9a),
        },
    ],
    platforms: Platforms {
        macos: true,
        windows: false,
    },
};

/// First Light's addresses the frames-ahead hooks read, call and write (main-module offsets).
pub struct FramesAddresses {
    /// [0xE0CA70, 0xE0CB30] the allocator pools of the five rings' third slots.
    pub pools: [u64; 5],
    /// [0x59d50] a pool's allocate (pool, size, alignment, tag).
    pub allocate: u64,
    /// [0x5a5e0] a pool's free (pool, address).
    pub free: u64,
    /// [0x5b92c0] the free of a held record's array.
    pub free_array: u64,
    /// [0x5ad00] the pool's deferred-free mark (`PSXRS_FRAMES_FREE_RING=1`).
    pub free_mark: u64,
    /// [0xF1BCC0] the game's command-buffer copy mode (`PSXRS_FRAMES_COPY=1`).
    pub copy_mode: u64,
    /// [0xD9E058] the word the slot switch leaves in rax.
    pub rotate_rax: u64,
    /// [0xe17e80] the GPU labels' array holder.
    pub labels: u64,
    /// [0x7d3cf10] the particle manager whose join waits a frame later.
    pub particle_manager: u64,
}

pub const FIRST_LIGHT: FramesAddresses = FramesAddresses {
    pools: [0xf1_0f00, 0xf1_0fc0, 0xf1_0f00, 0xf1_0f00, 0xf1_0fc0],
    allocate: 0x6_1ee0,
    free: 0x6_2770,
    free_array: 0x69_c860,
    free_mark: 0x6_2e20,
    copy_mode: 0x113_62c0,
    rotate_rax: 0xe9_7258,
    labels: 0xf2_e0b0,
    particle_manager: 0x7f9_a3a0,
};
