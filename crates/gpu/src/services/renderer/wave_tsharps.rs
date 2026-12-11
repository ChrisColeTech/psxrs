//! **Diagnostic, never for play.** With `PSXRS_DIAG_WAVE_TSHARPS`, each distinct image a
//! wave-model dispatch binds is printed once (binding, address, formats, size, the drawn
//! target it reads, if any), and each distinct depth target's Z and stencil base addresses,
//! so a dispatch that reads a stencil plane through its own T# can be told (docs/16 §5). A
//! dispatch that binds a depth target's stencil aspect for a plane's T# (`stencil_planes.rs`)
//! has the stencil it reads counted by value now and then (`drawn_stencil`).

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use os::GuestAccess;

use crate::constants::registers::{DEPTH_WRITE_BASE, STENCIL_READ_BASE, STENCIL_WRITE_BASE};
use crate::model::Registers;
use crate::model::descriptors::Texture;
use crate::services::platform::{DispatchImage, RenderDevice};

const SWITCH: &str = "PSXRS_DIAG_WAVE_TSHARPS";
const FILL_SWITCH: &str = "PSXRS_DIAG_STENCIL_FILL";
const STENCIL_COUNTS: usize = 24;
const STENCIL_EVERY: usize = 30;

pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os(SWITCH).is_some())
}

fn first(line: String) -> bool {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    seen.lock().is_ok_and(|mut seen| seen.insert(line))
}

/// The last depth target's stencil plane, from its registers.
static STENCIL_PLANE: AtomicU64 = AtomicU64::new(0);

/// With `PSXRS_DIAG_STENCIL_FILL=<byte>`, a wave-model image read from guest memory at the
/// last depth target's stencil plane has its memory filled with that byte first; the first
/// time, the bytes it held are counted by value. A bisect of what the lighting kernel does
/// with that plane, never a picture to keep. A plane bound as the depth target's stencil
/// aspect is not memory, and is left alone.
fn fill(texture: &Texture, target: bool, guest: &dyn GuestAccess) {
    static FILL: OnceLock<Option<u8>> = OnceLock::new();
    let wanted = FILL.get_or_init(|| std::env::var(FILL_SWITCH).ok()?.trim().parse().ok());
    let plane = STENCIL_PLANE.load(Ordering::Relaxed);
    let Some(byte) = *wanted else { return };
    if target || plane == 0 || texture.address != plane {
        return;
    }
    let rows = (texture.height as usize).div_ceil(64) * 64;
    let mut bytes = vec![0u8; texture.pitch as usize * rows];
    if first(format!("fill {plane:#x}")) && guest.read(plane, &mut bytes).is_ok() {
        eprintln!(
            "diag stencil plane {plane:#x} held {:?}; filled with {byte}",
            counts(&bytes)
        );
    }
    bytes.fill(byte);
    if let Err(error) = guest.write(plane, &bytes) {
        eprintln!("diag stencil fill failed: {error:?}");
    }
}

/// Each byte value present, with how many times.
fn counts(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut counts = [0usize; 256];
    bytes.iter().for_each(|it| counts[*it as usize] += 1);
    (0..256)
        .filter(|it| counts[*it] > 0)
        .map(|it| (it, counts[it]))
        .collect()
}

/// One bound image of a wave-model dispatch, and the drawn target it reads.
pub(super) fn image(binding: u32, texture: &Texture, read: Option<u64>, guest: &dyn GuestAccess) {
    fill(texture, read.is_some(), guest);
    if !on() {
        return;
    }
    let line = format!(
        "diag tsharp binding {binding} at {:#x} data {} number {} {}x{} tile {} levels {} \
         target {read:x?}",
        texture.address,
        texture.data_format,
        texture.number_format,
        texture.width,
        texture.height,
        texture.tile_mode,
        texture.levels
    );
    if first(line.clone()) {
        eprintln!("{line}");
    }
}

/// The stencil a dispatch is about to read through a plane's T#, counted by value from the
/// device's image: every `STENCIL_EVERY`th such dispatch, `STENCIL_COUNTS` times in all (a
/// read-back waits for the device), printed when the count differs from those before.
pub(super) fn drawn_stencil(device: &mut RenderDevice, images: &[DispatchImage]) {
    static SEEN: AtomicUsize = AtomicUsize::new(0);
    let plane = |it: &&DispatchImage| it.target.is_some_and(|t| t.address != it.key.address);
    let Some(image) = images.iter().find(plane).filter(|_| on()) else {
        return;
    };
    let seen = SEEN.fetch_add(1, Ordering::Relaxed);
    if !seen.is_multiple_of(STENCIL_EVERY) || seen / STENCIL_EVERY >= STENCIL_COUNTS {
        return;
    }
    let depth = image.key.address;
    match device.read_stencil(depth) {
        Ok(Some(bytes)) => {
            let line = format!("diag stencil of {depth:#x} read {:?}", counts(&bytes));
            if first(line.clone()) {
                eprintln!("{line}");
            }
        }
        Ok(None) => eprintln!("diag stencil of {depth:#x}: no stencil plane on the device"),
        Err(error) => eprintln!("diag stencil of {depth:#x} read failed: {error:?}"),
    }
}

/// A draw's depth target's planes.
pub(super) fn planes(registers: &Registers) {
    let base = |register: u32| u64::from(registers.get(register)) << 8;
    if base(STENCIL_READ_BASE) != 0 {
        STENCIL_PLANE.store(base(STENCIL_READ_BASE), Ordering::Relaxed);
    }
    if !on() {
        return;
    }
    let line = format!(
        "diag depth planes z {:#x} stencil read {:#x} stencil write {:#x}",
        base(DEPTH_WRITE_BASE),
        base(STENCIL_READ_BASE),
        base(STENCIL_WRITE_BASE)
    );
    if first(line.clone()) {
        eprintln!("{line}");
    }
}
