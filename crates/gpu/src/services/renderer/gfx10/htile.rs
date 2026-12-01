//! When the host's depth image may answer a depth test on a surface with HTILE. **Nothing here
//! writes guest memory,** and nothing is ever taken as cleared because of what HTILE holds.
//!
//! The image is used only while all of this holds, and anything else stops by name:
//! - **One of our draws cleared the whole surface,** depth and stencil. It was one rectangle,
//!   whose two triangles share no pixel, and an exact count of the samples that it passed is
//!   the surface's texels. A scissor, or a rectangle that covers less, passes fewer. A clear of
//!   one plane alone is refused (`depth`).
//! - **Every depth since then is from our own draws,** with the same layout. Another layout,
//!   or a target that overlaps, is refused (`Rendered::check`).
//! - **No packet wrote the depth, stencil or HTILE memory.** Every write and release into
//!   those ranges is refused before it happens, whatever it would put there
//!   (`Rendered::check_memory`). DMA, copies, fills, dispatches, and depth copy, resummarise
//!   and decompress draws aren't built, so they stop by name too.
//! - **That clear is in the same buffer, with no point between it and the test where the CPU
//!   could act on what the GPU did:** no write, release, wait, safe wait or flip
//!   (`Gfx10Queue::points`). So a title that waits for the GPU before it clears HTILE from the
//!   CPU, with any bytes, can't do it unseen in between.
//! - **The HTILE holds what it did at that clear.** It is read before and after the clear,
//!   and both must be the same. Every test compares all of it.
//!
//! **What this can't show (open in docs/waves/TETRIS.md):**
//! - A CPU write of the bytes that HTILE already holds, between the clear and the test, that
//!   waits for nothing from the GPU. If the title clears a surface that way, an old depth image
//!   is used where the console might have a cleared one. rps5e has the same
//!   gap: where it decides that HTILE clears a surface, it uses only fills and compute stores
//!   that it recorded (`backend.rs:1525`, `htile_slice_cleared`).
//! - Any CPU write to the depth or stencil plane. Comparing a 4K surface's planes took 9 ms
//!   for each test, so they aren't compared. The references track writes to the planes' pages
//!   and don't compare their bytes (rps5e `images/mod.rs:294`, AnyPS5 `DepthSurface.cpp:1099`).
//! - A CPU write after a test's comparison, before its draw has finished. Only the next test
//!   can find it, if its bytes still differ then.
//!
//! The comparison finds changes. **It never shows that there were none.**
//!
//! reference-matched: the size of the range, the same in both references
//! (`model::gfx10::surfaces`). If it is wrong, the comparison misses a part or stops too often.
//! It can't damage memory.

use std::collections::HashMap;

use os::GuestAccess;

use super::refuse;
use crate::model::Error;
use crate::model::gfx10::surfaces::Target;
use crate::services::platform::RenderDevice;
use crate::services::renderer::request::DrawRequest;

/// How a draw uses a depth surface with HTILE.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Use {
    /// It clears depth and stencil where it draws.
    Clears(Target),
    /// It tests depth.
    Tests(Target),
}

/// A surface's last full clear.
struct Clear {
    /// The last point before it where the CPU could act.
    point: u64,
    /// What the HTILE held, or why that isn't known.
    held: Result<Vec<u8>, String>,
    /// Whether a later draw, also a clear that isn't full, could have written depth.
    drawn: bool,
}

/// The last full clear of each surface, by the surface's address.
#[derive(Default)]
pub(in crate::services::renderer) struct Cleared(HashMap<u64, Clear>);

/// Whether a clear that `passed` this many samples covered the whole surface.
pub(super) fn covers(request: &DrawRequest, target: &Target, passed: Option<u64>) -> bool {
    let one = request.geometry.is_some() && (request.count, request.instances) == (3, 1);
    let (width, height) = (target.layout.width, target.layout.height);
    one && passed == Some(u64::from(width) * u64::from(height))
}

fn read(target: &Target, memory: &dyn GuestAccess) -> Result<Vec<u8>, String> {
    let (address, bytes) = target.htile().ok_or("the surface has no HTILE")?;
    let mut held = vec![0; bytes as usize];
    let read = memory.read(address, &mut held);
    read.map(|()| held).map_err(|error| error.to_string())
}

impl Cleared {
    /// Draws, and answers whether it tested depth with HTILE. `used` has the last point before
    /// the draw where the CPU could act. `memory` is the guest's, without the check for
    /// targets.
    pub(super) fn draw(
        &mut self,
        device: &mut RenderDevice,
        request: &DrawRequest,
        used: Option<(Use, u64)>,
        memory: &dyn GuestAccess,
    ) -> Result<bool, Error> {
        match used {
            None => device.draw(request).map(|()| false),
            Some((Use::Tests(target), point)) => {
                self.check(&target, point, memory)?;
                if request.viewport.min_depth < 0.0 {
                    self.check_depths(&target)?;
                }
                if request.depth_test.write {
                    self.writes(&target);
                }
                device.draw(request).map(|()| true)
            }
            Some((Use::Clears(target), point)) => {
                self.writes(&target);
                let before = read(&target, memory);
                let passed = device.draw_counting(request)?;
                if covers(request, &target, passed) {
                    self.add(&target, point, before, read(&target, memory));
                }
                Ok(false)
            }
        }
    }

    /// Records a full clear, with what the HTILE held before and after it.
    fn add(
        &mut self,
        target: &Target,
        point: u64,
        before: Result<Vec<u8>, String>,
        after: Result<Vec<u8>, String>,
    ) {
        let held = match (before, after) {
            (Ok(before), Ok(after)) if before == after => Ok(after),
            (Ok(_), Ok(_)) => Err("it changed during the clear".to_owned()),
            (Err(reason), _) | (_, Err(reason)) => Err(reason),
        };
        let drawn = false;
        self.0.insert(target.address, Clear { point, held, drawn });
    }

    /// Records a draw that could write depth, before it is drawn.
    fn writes(&mut self, target: &Target) {
        if let Some(clear) = self.0.get_mut(&target.address) {
            clear.drawn = true;
        }
    }

    /// Refuses a test of depths below 0 unless the surface only holds its last full clear
    /// (`range`).
    fn check_depths(&self, target: &Target) -> Result<(), Error> {
        match self.0.get(&target.address) {
            Some(clear) if !clear.drawn => Ok(()),
            _ => refuse(format!(
                "a test of depths below 0 on the surface at {:#x}, which holds more than one \
                 full clear, so its depths may not all be from 0 to 1",
                target.address
            )),
        }
    }

    /// Refuses a test that the host's image might not answer as the console would.
    fn check(&self, target: &Target, point: u64, memory: &dyn GuestAccess) -> Result<(), Error> {
        let htile = target.layout.htile;
        let what = format!("a depth test on a surface with HTILE at {htile:#x}");
        let Some(clear) = self.0.get(&target.address) else {
            return refuse(format!("{what}, which no draw has cleared in full"));
        };
        if clear.point != point {
            return refuse(format!(
                "{what}. Since its last full clear, a submit, write, release, wait or flip could \
                 have let the CPU clear it again: {} of them",
                point - clear.point
            ));
        }
        let held = match &clear.held {
            Err(reason) => {
                let when = "at its last full clear, which isn't known";
                return refuse(format!("{what}, and what that held {when}: {reason}"));
            }
            Ok(held) => held,
        };
        let now = match read(target, memory) {
            Ok(now) => now,
            Err(reason) => return refuse(format!("{what}, which can't be read: {reason}")),
        };
        let mut pairs = held.iter().zip(&now);
        let Some(at) = pairs.position(|(old, new)| old != new) else {
            return Ok(());
        };
        refuse(format!(
            "{what}, which something wrote after its last full clear: the byte at {:#x} was \
             {:#04x} and is {:#04x}",
            htile + at as u64,
            held[at],
            now[at]
        ))
    }
}

#[cfg(test)]
#[path = "tests/htile.rs"]
mod tests;
