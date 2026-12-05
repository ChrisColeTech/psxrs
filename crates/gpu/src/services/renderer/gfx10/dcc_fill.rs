//! A fast clear of a target already drawn into: a dispatch fills its DCC keys with one clear
//! code (GTA VI's program `94382e5b`, a `buffer_store_format_xyzw` of one value over the
//! keys), and the target then reads as that code's colour. The keys are guest memory the
//! device never writes, so the dispatch may store to them (`gfx10/dispatch/keys.rs`); after it
//! the keys are read, and the device's target is filled with the colour after the draws
//! before. Keys that aren't one fixed clear code are refused by name: 0x20 is the register
//! clear colour, which a dispatch doesn't name, and 0xff (uncompressed) says the texels are in
//! memory, which doesn't hold them. The codes are `dcc_start.rs`'s (rps5e `ps5gpu/src/dcc.rs`).

use os::GuestAccess;

use super::dcc_start::colour;
use super::refuse;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Target};
use crate::services::renderer::DeviceRenderer;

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

    /// The target's keys were filled: its device image becomes their clear colour.
    pub fn keys_filled(&mut self, target: &Target, guest: &dyn GuestAccess) -> Result<(), Error> {
        let Format::Color { order, .. } = target.layout.format else {
            return refuse(format!(
                "DCC keys of the depth target at {:#x}",
                target.address
            ));
        };
        let (address, at) = (target.layout.htile, target.address);
        let mut keys = vec![0; target.layout.htile_bytes() as usize];
        guest.read(address, &mut keys)?;
        let code = keys.first().copied().unwrap_or(0);
        let one = keys.iter().all(|key| *key == code);
        let found = one.then(|| colour(code, [0; 4], order)).flatten();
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
        match self.recorder.device()?.fill_target(at, color)? {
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
