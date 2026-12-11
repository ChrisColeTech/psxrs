//! **Diagnostic, never for play.** With `PSXRS_DIAG_PASS_DUMP=<folder>:<first>:<last>`, the
//! draws numbered `first..=last` (the draw trace's numbers) are watched for a change of
//! targets. At each change the targets the draws before it drew into, and the targets the
//! draw about to be recorded samples, are finished and written as their own bytes:
//! `<number>-<out|in>-<address>-<format>-<width>x<height>.bin`, level 0, tight rows. A frame's
//! passes can then be looked at one by one, to name the pass a wrong picture first shows in.
//! With `PSXRS_DIAG_PASS_DUMP_EACH` set as well, every draw in the range counts as a change, so
//! the draw a wrong texel first shows after can be named.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use ash::vk;

use super::super::RenderDevice;
use super::super::targets::target_read::copy_out;
use crate::constants::draw_trace::{PASS_DUMP_EACH_ENV, PASS_DUMP_ENV};
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::renderer::request::{Bound, DrawRequest};

struct Asked {
    folder: PathBuf,
    first: u64,
    last: u64,
}

fn asked() -> Option<&'static Asked> {
    static ASKED: OnceLock<Option<Asked>> = OnceLock::new();
    let parsed = ASKED.get_or_init(|| {
        let setting = std::env::var(PASS_DUMP_ENV).ok()?;
        let mut parts = setting.rsplitn(3, ':');
        let last = parts.next()?.parse().ok()?;
        let first = parts.next()?.parse().ok()?;
        let folder = PathBuf::from(parts.next()?);
        Some(Asked {
            folder,
            first,
            last,
        })
    });
    parsed.as_ref()
}

/// The aspect read and the bytes a texel of it takes, for the formats a dump can write.
fn texel(format: vk::Format) -> Option<(vk::ImageAspectFlags, u64)> {
    use vk::Format as F;
    let color = vk::ImageAspectFlags::COLOR;
    let depth = vk::ImageAspectFlags::DEPTH;
    Some(match format {
        F::R8_UNORM | F::R8_UINT | F::A8_UNORM_KHR => (color, 1),
        F::R8G8_UNORM | F::R16_SFLOAT | F::R16_UNORM | F::R16_UINT => (color, 2),
        F::D16_UNORM | F::D16_UNORM_S8_UINT => (depth, 2),
        F::R8G8B8A8_UNORM | F::R8G8B8A8_SRGB | F::B8G8R8A8_UNORM | F::B8G8R8A8_SRGB => (color, 4),
        F::R32_SFLOAT | F::R32_UINT | F::R16G16_SFLOAT | F::R16G16_UNORM => (color, 4),
        F::B10G11R11_UFLOAT_PACK32 | F::A2B10G10R10_UNORM_PACK32 => (color, 4),
        F::A2R10G10B10_UNORM_PACK32 => (color, 4),
        F::D32_SFLOAT | F::D32_SFLOAT_S8_UINT => (depth, 4),
        F::R16G16B16A16_SFLOAT | F::R16G16B16A16_UNORM | F::R32G32_SFLOAT => (color, 8),
        F::R32G32B32A32_SFLOAT => (color, 16),
        _ => return None,
    })
}

fn sampled(request: &DrawRequest) -> impl Iterator<Item = u64> + '_ {
    let stages = [Some(&request.vertex), request.pixel.as_ref()];
    let bound = stages.into_iter().flatten().flat_map(|stage| &stage.bound);
    bound.filter_map(|(_, bound)| match bound {
        Bound::Target(address, _) => Some(*address),
        _ => None,
    })
}

impl RenderDevice {
    /// Called before draw `number` is recorded (`flight.rs`).
    pub(super) fn pass_dump(&mut self, number: u64, request: &DrawRequest) -> Result<(), Error> {
        let Some(asked) = asked() else {
            return Ok(());
        };
        // With `PSXRS_DIAG_AT`, the range counts from the window's first draw.
        let at = crate::services::renderer::trace_window::within(number);
        if at.is_none_or(|at| at < asked.first || at > asked.last) {
            return Ok(());
        }
        static BEFORE: Mutex<Vec<u64>> = Mutex::new(Vec::new());
        let now: Vec<u64> = request.drawn_into().map(|spec| spec.address).collect();
        let before = match BEFORE.lock() {
            Ok(mut held) => std::mem::replace(&mut *held, now.clone()),
            Err(_) => return Ok(()),
        };
        if before == now && std::env::var_os(PASS_DUMP_EACH_ENV).is_none() {
            return Ok(());
        }
        self.finish(Flush::TargetShown)?;
        for address in &before {
            self.dump_one(asked, number, "out", *address)?;
        }
        let read: Vec<u64> = sampled(request).collect();
        for address in read.iter().filter(|address| !before.contains(address)) {
            self.dump_one(asked, number, "in", *address)?;
        }
        Ok(())
    }

    fn dump_one(
        &mut self,
        asked: &Asked,
        number: u64,
        kind: &str,
        address: u64,
    ) -> Result<(), Error> {
        let Some(target) = self.targets.get(&address) else {
            eprintln!("pass dump {number}: {kind} {address:#x} is no target");
            return Ok(());
        };
        let (spec, fresh) = (target.spec, target.fresh);
        let Some(read) = texel(spec.format).filter(|_| !fresh) else {
            eprintln!("pass dump {number}: {kind} {spec:?} fresh {fresh} not written");
            return Ok(());
        };
        let extent = vk::Extent2D {
            width: spec.width,
            height: spec.height,
        };
        let bytes = copy_out(self, address, &[extent], read)?;
        let name = format!(
            "{number:07}-{kind}-{address:x}-{:?}-{}x{}.bin",
            spec.format, spec.width, spec.height
        );
        let _ = std::fs::create_dir_all(&asked.folder);
        let _ = std::fs::write(asked.folder.join(name), bytes);
        Ok(())
    }
}
