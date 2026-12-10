//! **Diagnostic, never for play.** With `PSXRS_DIAG_WAVE_TSHARPS`, each distinct image a
//! wave-model dispatch binds is printed once (binding, address, formats, size, whether a drawn
//! target is at its address), and each distinct depth target's Z and stencil base addresses,
//! so a dispatch that reads a stencil plane through its own T# can be told (docs/16 §5).

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use os::GuestAccess;

use crate::constants::registers::DEPTH_WRITE_BASE;
use crate::model::Registers;
use crate::model::descriptors::Texture;

const SWITCH: &str = "PSXRS_DIAG_WAVE_TSHARPS";
const FILL_SWITCH: &str = "PSXRS_DIAG_STENCIL_FILL";
/// `DB_STENCIL_READ_BASE` and `DB_STENCIL_WRITE_BASE` (gfx7: Z read, stencil read, Z write,
/// stencil write at 0xa012..0xa015).
const STENCIL_READ_BASE: u32 = 0xa013;
const STENCIL_WRITE_BASE: u32 = 0xa015;

fn on() -> bool {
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

/// With `PSXRS_DIAG_STENCIL_FILL=<byte>`, a wave-model image read at the last depth target's
/// stencil plane (which psxrs never puts in memory on gfx7) has its memory filled with that
/// byte first; the first time, the bytes it held are counted by value. A bisect of what the
/// lighting kernel does with that plane, never a picture to keep.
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
        let mut counts = [0usize; 256];
        bytes.iter().for_each(|it| counts[*it as usize] += 1);
        let held: Vec<_> = (0..256)
            .filter(|it| counts[*it] > 0)
            .map(|it| (it, counts[it]))
            .collect();
        eprintln!("diag stencil plane {plane:#x} held {held:?}; filled with {byte}");
    }
    bytes.fill(byte);
    if let Err(error) = guest.write(plane, &bytes) {
        eprintln!("diag stencil fill failed: {error:?}");
    }
}

/// One bound image of a wave-model dispatch.
pub(super) fn image(binding: u32, texture: &Texture, target: bool, guest: &dyn GuestAccess) {
    fill(texture, target, guest);
    if !on() {
        return;
    }
    let line = format!(
        "diag tsharp binding {binding} at {:#x} data {} number {} {}x{} tile {} levels {} \
         target {target}",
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
