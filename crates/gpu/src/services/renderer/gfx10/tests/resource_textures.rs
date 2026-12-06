#![allow(clippy::expect_used)]

use std::sync::Mutex;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::ImageShape;

use super::bound;
use crate::model::gfx10::surfaces::{Format, Layout, Rendered, Target};
use crate::services::gfx10::Checked;
use crate::services::renderer::request::Bound;

pub const AT: u64 = 0x10_0000;

pub fn words(width: u32, height: u32) -> [u32; 8] {
    let width = width - 1;
    [
        (AT >> 8) as u32,
        56 << 20 | (width & 3) << 30,
        width >> 2 | (height - 1) << 14,
        0x9000_0fac,
        0,
        0,
        0,
        0,
    ]
}

#[derive(Default)]
pub struct Memory {
    pub calls: Mutex<Vec<(&'static str, u64, usize)>>,
    pub unknown: bool,
    pub denied: bool,
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.calls
            .lock()
            .expect("calls")
            .push(("read", address, bytes.len()));
        if self.denied {
            return Err(RegistryError::new(
                "test",
                "read",
                format!("{address:#x}+{:#x}", bytes.len()),
            ));
        }
        bytes.fill(17);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("texture binding writes nothing")
    }
    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        assert_eq!(since, None);
        self.calls
            .lock()
            .expect("calls")
            .push(("watch", address, length as usize));
        if self.unknown {
            return Watched::unknown();
        }
        Watched {
            stamp: Some(Stamp {
                epoch: 7,
                layout: 3,
            }),
            unchanged: true,
        }
    }
}

#[test]
fn ps5_first_use_checks_before_reading_and_carries_the_stamp() {
    let memory = Memory::default();
    let rendered = Rendered::default();
    let check = |at, bytes| rendered.check_memory(at, bytes);
    let checked = Checked::new(&memory, &check);
    let Bound::Texture(texture) =
        bound(words(8, 8), ImageShape::Plane, &rendered, &checked, &|_| {
            None
        })
        .expect("texture")
    else {
        panic!("not a texture")
    };
    assert_eq!(
        texture.stamp,
        Some(Stamp {
            epoch: 7,
            layout: 3
        })
    );
    assert_eq!(texture.bytes.len(), 256 * 8, "full padded rows");
    assert_eq!(
        *memory.calls.lock().expect("calls"),
        [("watch", AT, 2048), ("read", AT, 2048)]
    );
}

#[test]
fn ps5_unknown_watch_and_failed_read_remain_full_reads() {
    for denied in [false, true] {
        let memory = Memory {
            unknown: true,
            denied,
            ..Memory::default()
        };
        let found = bound(
            words(8, 8),
            ImageShape::Plane,
            &Rendered::default(),
            &memory,
            &|_| None,
        );
        if denied {
            let error = found.err().expect("refused").to_string();
            assert!(error.contains("0x100000+0x800"), "{error}");
        } else {
            let Bound::Texture(texture) = found.expect("texture") else {
                panic!("texture")
            };
            assert_eq!(texture.stamp, None);
            assert_eq!(texture.bytes.len(), 2048);
        }
        assert_eq!(
            *memory.calls.lock().expect("calls"),
            [("watch", AT, 2048), ("read", AT, 2048)]
        );
    }
}

#[test]
fn ps5_full_range_limit_is_checked_before_watch_or_lookup() {
    let memory = Memory::default();
    let lookup = |_: &_| panic!("oversized texture must not reach the cache");
    let error = bound(
        words(16384, 16384),
        ImageShape::Plane,
        &Rendered::default(),
        &memory,
        &lookup,
    )
    .err()
    .expect("over read limit")
    .to_string();
    assert!(error.contains("a draw reads 0x40000000 bytes"), "{error}");
    assert!(memory.calls.lock().expect("calls").is_empty());
}

#[test]
fn ps5_checked_target_stencil_and_htile_ranges_cannot_reach_watch() {
    for (address, stencil, htile) in [(AT - 256, 0, 0), (AT * 2, AT, 0), (AT * 2, 0, AT)] {
        let mut rendered = Rendered::default();
        rendered.add(Target {
            address,
            layout: Layout {
                width: 128,
                height: 128,
                swizzle: 24,
                format: Format::Depth(3),
                stencil,
                htile,
                levels: 1,
                level: 0,
            },
        });
        let memory = Memory::default();
        let check = |at, bytes| rendered.check_memory(at, bytes);
        let checked = Checked::new(&memory, &check);
        let error = bound(words(8, 8), ImageShape::Plane, &rendered, &checked, &|_| {
            None
        })
        .err()
        .expect("alias refused")
        .to_string();
        assert!(error.contains("are in the render target"), "{error}");
        assert!(memory.calls.lock().expect("calls").is_empty());
    }
}

#[test]
fn ps5_a_stored_image_binds_the_devices_image_as_it_was_stored() {
    use crate::model::gfx10::descriptors::Image;
    use crate::model::gfx10::stored_images::StoredImage;
    let image = Image::from_words(words(8, 8)).expect("T#");
    let texture = image.in_memory().expect("in memory");
    let mut rendered = Rendered::default();
    rendered.stored.store(StoredImage {
        texture,
        bytes: 2048,
    });
    let memory = Memory::default();
    let found = bound(words(8, 8), ImageShape::Plane, &rendered, &memory, &|_| {
        panic!("a stored image is not a kept texture")
    });
    let Bound::Stored(key, _) = found.expect("stored") else {
        panic!("not the stored image")
    };
    assert_eq!(
        (key.address, key.extent.width, key.extent.height),
        (AT, 8, 8)
    );
    assert_eq!(key.format, ash::vk::Format::R8G8B8A8_UNORM);
    assert!(!key.volume);
    let other = bound(words(8, 4), ImageShape::Plane, &rendered, &memory, &|_| {
        None
    });
    let error = other.err().expect("another size").to_string();
    assert!(error.contains("that a dispatch stored as"), "{error}");
    assert!(memory.calls.lock().expect("calls").is_empty());
}
