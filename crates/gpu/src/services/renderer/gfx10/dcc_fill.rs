//! A fast clear of a target already drawn into: a dispatch fills its DCC keys with one clear
//! code (GTA VI's program `94382e5b`, a `buffer_store_format_xyzw` of one value over the
//! keys), and the target then reads as that code's colour. The keys are guest memory the
//! device never writes, so the dispatch may store to them (`gfx10/dispatch/keys.rs`); after it
//! the keys are read, and the device's target is filled with the colour after the draws
//! before. Keys of 0x10 ("single") say each 256-byte block is its first texel: when those are
//! all one colour, the target is filled with it (`dcc_single.rs`). Other keys that aren't one
//! fixed clear code are refused by name: 0x20 is the register clear colour, which a dispatch
//! doesn't name, and 0xff (uncompressed) says the texels are in memory, which doesn't hold
//! them. The codes are `dcc_start.rs`'s (rps5e `ps5gpu/src/dcc.rs`).

use os::GuestAccess;

use super::dcc_single::{self as single, SINGLE};
use super::dcc_start::colour;
use super::refuse;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Layout, Target};
use crate::services::renderer::DeviceRenderer;

type Done = Result<(), Error>;

/// The drawn colour target whose DCC keys hold all of these bytes.
pub(crate) fn keys_of(targets: &[Target], address: u64, bytes: u64) -> Option<Target> {
    let inside = |target: &&Target| {
        let (keys, size) = (target.layout.htile, target.layout.htile_bytes());
        let color = matches!(target.layout.format, Format::Color { .. });
        color && keys != 0 && address >= keys && address.saturating_add(bytes) <= keys + size
    };
    targets.iter().find(inside).copied()
}

impl DeviceRenderer {
    /// The drawn colour target whose DCC keys hold all of these bytes.
    pub fn keys_target(&self, address: u64, bytes: u64) -> Option<Target> {
        keys_of(self.rendered.targets(), address, bytes)
    }

    /// The target's keys in `filled` (an address and bytes) were filled: each level whose keys
    /// are there becomes their clear colour on the device, and counts as drawn.
    pub fn keys_filled(
        &mut self,
        target: &Target,
        (at, bytes): (u64, u64),
        guest: &dyn GuestAccess,
    ) -> Done {
        for level in target.levels_in(at, bytes) {
            self.level_filled(target, level, guest)?;
            let layout = Layout {
                level,
                ..target.layout
            };
            self.rendered.add(Target { layout, ..*target });
        }
        Ok(())
    }

    /// `keys_filled` for one level.
    fn level_filled(&mut self, target: &Target, level: u32, guest: &dyn GuestAccess) -> Done {
        let Format::Color { order, .. } = target.layout.format else {
            return refuse(format!(
                "DCC keys of the depth target at {:#x}",
                target.address
            ));
        };
        let at = target.address;
        let (address, bytes) = target.level_metadata(level).unwrap_or_default();
        let mut keys = vec![0; bytes as usize];
        guest.read(address, &mut keys)?;
        let code = keys.first().copied().unwrap_or(0);
        let one = keys.iter().all(|key| *key == code);
        let found = match code {
            SINGLE if one => {
                let layout = Layout {
                    level,
                    ..target.layout
                };
                Some(single::colour_of(&Target { layout, ..*target }, guest)?)
            }
            _ => one.then(|| colour(code, [0; 4], order)).flatten(),
        };
        let Some(color) = found.filter(|_| code != 0x20) else {
            return refuse(format!(
                "a dispatch filled the DCC keys at {address:#x} of the target at {at:#x}, drawn \
                 into, with {}",
                match one {
                    true => format!("{code:#x}, not a fixed clear code"),
                    false => "more than one code".to_owned(),
                }
            ));
        };
        match self.recorder.device()?.fill_target(at, color, level)? {
            true => Ok(()),
            false => Err(Error::Driver(format!(
                "the device has no target at {at:#x}"
            ))),
        }
    }
}

#[cfg(test)]
#[path = "tests/dcc_fill.rs"]
mod tests;
