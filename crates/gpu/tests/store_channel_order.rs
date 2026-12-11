//! A dispatch's `image_store` through a T# whose channel selects are not in memory order, on
//! the device, in both compute paths (`renderer/compute_store_orders.rs`): the program's red
//! lands in the component the T# selects red from, as the console writes it. First Light's
//! lighting dispatch stores its HDR scene through a blue-first T#; stored in order, the
//! scene's red and blue changed places every frame. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
#[path = "../../shader/tests/support/wave_images.rs"]
mod wave_images;
#[path = "support/wave_memory.rs"]
mod wave_memory;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

use wave_memory::{GUEST, Memory, TEXTURE, enabled};

/// The user data of `wave_images`, its T# selecting blue, green, red, alpha.
fn blue_first() -> Vec<u32> {
    let mut descriptor = wave_images::texture(TEXTURE);
    descriptor[3] = descriptor[3] & !0xfff | 6 | 5 << 3 | 4 << 6 | 7 << 9;
    let mut user = wave_programs::buffer(GUEST, 0x1000);
    user.extend(descriptor);
    user.extend(wave_images::sampler());
    user
}

/// Each lane stored (lane / 255, 1, 0, 1): its red is the texel's third byte.
fn red_is_third(memory: &Memory) {
    let side = wave_images::SIDE;
    for lane in 0..64 {
        let (x, y) = (lane % side, lane / side);
        let at = TEXTURE + u64::from(y * wave_images::PITCH + x) * 4;
        let found = memory.read_at(at, 1)[0].to_le_bytes();
        let [red, green, blue, alpha] = wave_images::stored_texel(lane);
        assert_eq!(found, [blue, green, red, alpha], "lane {lane}");
    }
}

#[test]
fn the_wave_model_stores_through_the_selects() {
    if !enabled() {
        return;
    }
    let memory = Memory::new();
    let binary = wave_programs::program(&wave_images::STORE_TEXEL, blue_first());
    gpu::execute_wave(&binary, wave_images::IMAGE_RESOURCES, [1, 1, 1], &memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
    red_is_third(&memory);
}

#[test]
fn the_lane_path_stores_through_the_selects() {
    if !enabled() {
        return;
    }
    let memory = Memory::new();
    let resources = wave_images::IMAGE_RESOURCES;
    let program = &wave_images::STORE_TEXEL;
    let binary = lane_programs::binary(program, blue_first(), resources, [64, 1, 1]);
    gpu::execute_lane(&binary, [1, 1, 1], &memory).unwrap_or_else(|error| panic!("{error:?}"));
    red_is_third(&memory);
}
