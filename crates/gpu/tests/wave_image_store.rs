//! `image_store` in the wave model on the device (docs/waves/M7.md §14): every lane of one
//! 64-lane wave stores its own texel of an 8 x 8 RGBA8 unorm texture through the T# in its
//! SGPRs, and the dispatch writes the image back to the texture's guest memory, which then
//! holds what each lane stored. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/wave_images.rs"]
mod wave_images;
#[path = "support/wave_memory.rs"]
mod wave_memory;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

use wave_memory::{GUEST, Memory, TEXTURE, enabled};

#[test]
fn every_lane_stores_its_texel_to_guest_memory() {
    if !enabled() {
        return;
    }
    let memory = Memory::new();
    let mut user = wave_programs::buffer(GUEST, 0x1000);
    user.extend(wave_images::texture(TEXTURE));
    user.extend(wave_images::sampler());
    let binary = wave_programs::program(&wave_images::STORE_TEXEL, user);
    gpu::execute_wave(&binary, wave_images::IMAGE_RESOURCES, [1, 1, 1], &memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
    let side = wave_images::SIDE;
    for lane in 0..64 {
        let (x, y) = (lane % side, lane / side);
        let at = TEXTURE + u64::from(y * wave_images::PITCH + x) * 4;
        let found = memory.read_at(at, 1)[0].to_le_bytes();
        let expected = wave_images::stored_texel(lane);
        assert_eq!(found, expected, "lane {lane} at ({x}, {y})");
    }
}
