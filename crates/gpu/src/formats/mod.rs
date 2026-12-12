//! Pure readers over bytes and words: nothing here touches a device.

pub mod compute_record;
pub mod draw_record;
pub mod gfx10;
pub(crate) mod module_codec;
pub mod pm4;
mod record_cursor;
pub mod rectangles;
mod resource_built;
mod resource_codec;
mod resource_parts;
pub mod spirv;
