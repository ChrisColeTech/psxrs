#![allow(clippy::expect_used)]

//! Which storing draws are drawn alone and written back (`StageRequest::writes_back`): a store
//! to guest memory is; a store to a render target, which the device keeps, is recorded with its
//! batch (docs/waves/FLWIN-BACK.md).

use os::{GuestAccess, RegistryError};
use shader::ImageShape;

use crate::model::descriptors::Texture;
use crate::services::renderer::bound_texture::stored_image;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::StageRequest;

const AT: u64 = 0x1_0000;
const SIDE: u32 = 8;

/// Zeroed guest memory.
struct Zeros;

impl GuestAccess for Zeros {
    fn read(&self, _address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        Ok(())
    }

    fn write(&self, _address: u64, _bytes: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
}

/// A linear 8 by 8 T# of 32-bit texels at `AT`.
fn linear() -> Texture {
    Texture::from_words([
        (AT >> 8) as u32,
        (AT >> 40) as u32 | 10 << 20,
        (SIDE - 1) | (SIDE - 1) << 14,
        0xfac | 9 << 28,
        (SIDE - 1) << 13,
        0,
        0,
        0,
    ])
}

/// A pixel stage that stores to the T#, which is a render target's address when `target`.
fn storing(target: bool) -> StageRequest {
    let mut pool = Pool::default();
    let is_target = move |at: u64| target.then_some(at);
    let bound = stored_image(
        &linear(),
        ImageShape::Plane,
        &is_target,
        (&Zeros, &mut pool),
    );
    StageRequest {
        spirv: Vec::new().into(),
        bound: vec![(0, bound.expect("a stored image"))],
        trace: None,
    }
}

#[test]
fn a_store_to_guest_memory_is_written_back() {
    let stage = storing(false);
    let spec = stage.stored().next().expect("a stored image");
    assert!(!spec.target);
    assert!(
        spec.bytes.len() >= (SIDE * SIDE * 4) as usize,
        "its bytes are read"
    );
    assert!(stage.writes_back());
}

#[test]
fn a_store_to_a_render_target_writes_nothing_back() {
    let stage = storing(true);
    let spec = stage.stored().next().expect("a stored image");
    assert!(spec.target && spec.bytes.is_empty());
    assert!(
        !stage.writes_back(),
        "the device keeps the target: no wait, no write-back"
    );
}

#[test]
fn a_stage_that_stores_nothing_writes_nothing_back() {
    let stage = StageRequest {
        spirv: Vec::new().into(),
        bound: Vec::new(),
        trace: None,
    };
    assert!(!stage.writes_back());
}
