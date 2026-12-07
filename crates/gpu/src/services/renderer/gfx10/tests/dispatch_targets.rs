#![allow(clippy::expect_used)]

//! A dispatch's T# that is a drawn colour target, DCC keys and all: bound as the target, its
//! levels read only where drawn, a store making its level drawn. With no device.

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::ImageShape;

use super::Drawn;
use crate::model::gfx10::descriptors::Image;
use crate::model::gfx10::surfaces::{Format, Layout, Rendered, Target};

const AT: u64 = 0x10_0000;
const KEYS: u64 = 0x80_0000;

/// A 64 x 64 2D T# of format 56 in colour blocks, read through DCC keys at `KEYS`.
fn compressed() -> [u32; 8] {
    let width = 63;
    [
        (AT >> 8) as u32,
        56 << 20 | (width & 3) << 30,
        width >> 2 | 63 << 14,
        0x9000_0fac | 27 << 20,
        0,
        0,
        1 << 21 | ((KEYS >> 8) as u32 & 0xff) << 24,
        (KEYS >> 16) as u32,
    ]
}

/// The target the T# is, its keys at `KEYS`, `level` drawn of `levels`.
fn target(level: u32) -> Target {
    let image = Image::from_words(compressed()).expect("a T#");
    let texture = image.texture;
    Target {
        address: AT,
        layout: Layout {
            width: 64,
            height: 64,
            swizzle: 27,
            format: Format::Color {
                data: texture.data_format,
                number: texture.number_format,
                order: 0,
            },
            htile: KEYS,
            stencil: 0,
            levels: texture.levels,
            level,
        },
    }
}

fn drawn(targets: &[Target]) -> Drawn<'static> {
    let mut rendered = Rendered::default();
    targets.iter().for_each(|it| rendered.add(*it));
    Drawn::of(&rendered)
}

#[test]
fn a_dcc_target_is_bound_as_itself_and_memory_is_refused_without_one() {
    let image = Image::from_words(compressed()).expect("a T#");
    assert!(image.is(&target(0)), "the T# is the target");
    let (texture, bytes, (start, span), is_target) =
        drawn(&[target(0)]).placed(compressed()).expect("a target");
    assert!(is_target);
    assert_eq!((texture.address, start), (AT, 0));
    assert!(
        bytes >= 64 * 64 * 4 && span >= 64 * 64 * 4,
        "{bytes:#x} {span:#x}"
    );
    let error = Drawn::default().placed(compressed()).expect_err("memory");
    assert!(
        error.to_string().contains("read through DCC keys"),
        "{error}"
    );
}

/// Memory whose every byte is 0xff: DCC keys that all say uncompressed.
struct Uncompressed;

impl GuestAccess for Uncompressed {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0xff);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
    fn watch(&self, _: u64, _: u64, _: Option<Stamp>) -> Watched {
        Watched::unknown()
    }
}

/// o16: a dispatch read the T# before anything drew into its target: memory, its keys read as
/// a draw reads them.
#[test]
fn a_dcc_t_sharp_that_is_no_target_is_memory_when_its_keys_say_uncompressed() {
    let found = Drawn::default().reading(&Uncompressed);
    let (texture, .., is_target) = found.placed(compressed()).expect("memory");
    assert_eq!((texture.address, is_target), (AT, false));
}

#[test]
fn another_t_sharp_at_a_target_s_address_is_refused_by_name() {
    let mut other = compressed();
    other[2] = (other[2] & !(0x3fff << 14)) | 31 << 14;
    let error = drawn(&[target(0)]).placed(other).expect_err("refused");
    let text = error.to_string();
    assert!(
        text.contains("binds the render target at 0x100000"),
        "{text}"
    );
}

#[test]
fn levels_read_must_be_drawn_and_a_store_makes_its_level_drawn() {
    let found = drawn(&[target(0)]);
    let image = Image::from_words(compressed()).expect("a T#");
    let mut texture = image.texture;
    assert!(
        found
            .check(&texture, ImageShape::Plane, (false, true))
            .is_ok()
    );
    assert!(
        found
            .check(&texture, ImageShape::Layers, (true, true))
            .is_ok()
    );
    let error = (found.check(&texture, ImageShape::Volume, (false, true))).expect_err("a volume");
    assert!(error.to_string().contains("as Volume"), "{error}");
    assert_eq!(found.stored_level(&texture), None, "level 0 was drawn");
    texture.base_level = 1;
    texture.last_level = 1;
    let error = (found.check(&texture, ImageShape::Plane, (false, true))).expect_err("undrawn");
    assert!(error.to_string().contains("reads level 1"), "{error}");
    assert!(
        found
            .check(&texture, ImageShape::Plane, (true, false))
            .is_ok(),
        "stored only"
    );
    let error = (found.check(&texture, ImageShape::Plane, (true, true))).expect_err("read too");
    assert!(error.to_string().contains("reads level 1"), "{error}");
    let level = found.stored_level(&texture).expect("a new level");
    assert_eq!((level.address, level.layout.level), (AT, 1));
    assert_eq!(level.layout.htile, KEYS);
}

/// Memory whose every byte is `.0`.
struct Filled(u8);

impl GuestAccess for Filled {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(self.0);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
    fn watch(&self, _: u64, _: u64, _: Option<Stamp>) -> Watched {
        Watched::unknown()
    }
}

/// p2: a T# naming levels of a target that only drew level 0 reads memory there. The image's
/// zeros are that when the keys say clear to zero, or uncompressed over zero texels; any
/// other memory is refused by name.
#[test]
fn undrawn_levels_are_read_where_memory_says_zeros() {
    let mut chain = target(0);
    chain.layout.levels = 3;
    let mut texture = Image::from_words(compressed()).expect("a T#").texture;
    (texture.base_level, texture.last_level, texture.levels) = (0, 2, 3);
    let check = |memory: &dyn GuestAccess| {
        let mut rendered = Rendered::default();
        rendered.add(chain);
        let found = Drawn::of(&rendered).reading(memory);
        found.check(&texture, ImageShape::Plane, (false, true))
    };
    assert!(check(&Filled(0x00)).is_ok(), "keys that all clear to zero");
    let error = check(&Filled(0xff)).expect_err("texels that are not zeros");
    assert!(error.to_string().contains("not zeros"), "{error}");
    let error = check(&Filled(0x07)).expect_err("another key");
    assert!(error.to_string().contains("DCC keys 0x07"), "{error}");
}
