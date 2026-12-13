//! Two frames in flight for First Light (docs/waves/ISSREF.md item 3): the reference's lifted
//! hooks (`port/native/hooks.c`), translated into Rust over the title's patch table
//! (`lift::title_hooks`). The frame submit waits for frame N-2's label instead of N-1's, the
//! five per-frame ring allocators of the graphics context get a third slot, the deferred frees
//! are held one frame more, the late particle read waits for the queued GPU work, and the
//! particle manager's join waits for the previous frame's chain.
//!
//! On by default on the Mac, off on Windows (the patch's platform setting);
//! `PSXRS_FRAMES_AHEAD=0` turns it off, `=1` on. Its sites' bytes are checked again in guest
//! memory at the first hook. The Mac's image calls the hooks in its own process; the Windows
//! runner sends each through its thread's import slot (`lift_protocol::slot_hooks`). Both reach
//! the guest through the same `Guest`.

#[path = "frames_ahead/particles.rs"]
mod particles;
#[path = "frames_ahead/rotate.rs"]
mod rotate;

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use os::{GuestAccess, RegistryError};

use crate::lift::title_hooks::{self, FIRST_LIGHT, FRAMES_AHEAD, FramesAddresses};

/// A hook as the image's callback takes it: the id and the guest's registers.
pub(super) type Hook = Arc<dyn Fn(u32, &mut [u64; 16]) -> bool + Send + Sync>;

/// What the hooks reach: guest memory, a guest function on the calling thread (four arguments),
/// and the wait for the GPU work queued so far.
pub(super) struct Guest {
    pub memory: Arc<dyn GuestAccess>,
    pub call: Box<dyn Fn(u64, [u64; 4]) -> Option<u64> + Send + Sync>,
    pub settle: Box<dyn Fn() -> Result<(), RegistryError> + Send + Sync>,
    pub stopped: Box<dyn Fn() -> bool + Send + Sync>,
}

const RBX: usize = 3;
const R12: usize = 12;
const R13: usize = 13;

/// The hooks' state ([hooks.c] `frames_ready`, `frames_third`, `phys`, `frames_held`, ...).
struct State {
    /// -1 until the first slot switch, then 1 with the third slots, 0 without.
    ready: i32,
    third: [u64; 5],
    phys: [[u64; 3]; 5],
    active: [i32; 5],
    held: [u8; 24],
    /// r12 (the graphics context) and r13 (the labels' holder) at the wait.
    context: u64,
    labels: u64,
}

pub(super) struct Frames {
    guest: Guest,
    base: u64,
    at: &'static FramesAddresses,
    state: Mutex<State>,
    particles: particles::Particles,
    /// Whether the sites' bytes are in guest memory (`check`).
    checked: OnceLock<bool>,
}

/// The run's hooks for `title`, its main module at `base`: none for a title without the patch,
/// or with it off, or when its bytes are not in guest memory ([hooks.c] `native_frames_init`).
pub(super) fn install(title: &str, base: u64, guest: Guest) -> Option<Hook> {
    if title != FRAMES_AHEAD.title {
        return None;
    }
    let on = match std::env::var("PSXRS_FRAMES_AHEAD").as_deref() {
        Ok("0") => false,
        Ok("1") => true,
        _ if cfg!(windows) => FRAMES_AHEAD.platforms.windows,
        _ => FRAMES_AHEAD.platforms.macos,
    };
    if !on {
        println!("frames ahead: off");
        return None;
    }
    let frames = Arc::new(Frames::new(guest, base, &FIRST_LIGHT));
    Some(Arc::new(move |id, gpr| frames.hook(id, gpr)))
}

impl Frames {
    pub(super) fn new(guest: Guest, base: u64, at: &'static FramesAddresses) -> Self {
        let state = State {
            ready: -1,
            third: [0; 5],
            phys: [[0; 3]; 5],
            active: [-1; 5],
            held: [0; 24],
            context: 0,
            labels: 0,
        };
        Self {
            guest,
            base,
            at,
            state: Mutex::new(state),
            particles: particles::Particles::from_env(),
            checked: OnceLock::new(),
        }
    }

    /// The hook `id` with the guest's registers; `true` continues at its resume address.
    pub(super) fn hook(&self, id: u32, gpr: &mut [u64; 16]) -> bool {
        let Some((_, site)) = title_hooks::site_of(id) else {
            return false;
        };
        if !*self.checked.get_or_init(|| self.check()) {
            return false;
        }
        match site.name {
            "frames-wait" => self.wait(gpr),
            "frames-rotate" => self.rotate(gpr),
            "frames-free" => {
                self.free(gpr);
                false
            }
            "frames-particles" => {
                self.particles();
                false
            }
            "particle-join" => self.join(gpr),
            _ => false,
        }
    }

    /// Whether every site has its bytes in guest memory, told once ([hooks.c]
    /// `native_frames_init`; the modules are loaded by the first hook).
    fn check(&self) -> bool {
        for site in FRAMES_AHEAD.sites {
            let mut found = vec![0; site.original.len()];
            let read = self.guest.memory.read(self.base + site.offset, &mut found);
            if read.is_err() || found != site.original {
                println!(
                    "frames ahead: code check failed at {}, not installed",
                    site.name
                );
                return false;
            }
        }
        println!("frames ahead: two frames in flight (third allocator slots, wait for N-2)");
        true
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// [hooks.c] `hook_frames_wait`: rbx = [r12+0x130] - 1, so the wait is for frame N-2's
    /// label. New: without third slots (their allocation failed) the wait stays N-1's.
    fn wait(&self, gpr: &mut [u64; 16]) -> bool {
        let mut state = self.state();
        state.context = gpr[R12];
        state.labels = gpr[R13];
        let Some(submitted) = self.u64(gpr[R12] + 0x130) else {
            return false;
        };
        let behind = u64::from(state.ready != 0);
        gpr[RBX] = submitted.wrapping_sub(behind);
        true
    }

    fn u64(&self, address: u64) -> Option<u64> {
        let mut word = [0; 8];
        self.guest.memory.read(address, &mut word).ok()?;
        Some(u64::from_le_bytes(word))
    }

    fn u32(&self, address: u64) -> Option<u32> {
        let mut word = [0; 4];
        self.guest.memory.read(address, &mut word).ok()?;
        Some(u32::from_le_bytes(word))
    }

    fn put(&self, address: u64, bytes: &[u8]) -> Option<()> {
        self.guest.memory.write(address, bytes).ok()
    }
}

#[cfg(test)]
#[path = "tests/frames_ahead.rs"]
mod tests;
