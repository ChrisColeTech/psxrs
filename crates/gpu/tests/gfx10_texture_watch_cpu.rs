#![allow(dead_code, clippy::expect_used)]

//! CPU integration of the production PS5 texture caller, watch and byte-compare code.
//! Only the opaque Vulkan image owner and scratch/read adapters are test doubles. Device
//! lifetime and pixels are exercised separately by gfx10_texture_watch_device.

pub use gpu::{formats, model};
#[path = "support/watch_cpu/constants.rs"]
mod constants;
#[path = "support/watch_cpu/mod.rs"]
mod services;
