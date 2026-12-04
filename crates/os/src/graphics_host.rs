//! The boundary between the system libraries and the GPU stack. `os` cannot name the `gpu` crate
//! (docs/00 section 1: `gpu` depends on `os`), so the VideoOut and GnmDriver families talk to it
//! through `GraphicsHost`, which `gpu` implements and the runner wires in. `GuestAccess` is guest
//! memory outside an import call: the GPU reads surfaces and command buffers through it, and the
//! vblank thread writes the buffer labels.

pub mod watch;

use crate::RegistryError;

/// Guest memory by guest address, usable from any thread at any time.
pub trait GuestAccess: Send + Sync {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError>;
    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError>;

    /// Looks at `length` bytes at `address` with the write watch, and says whether they are
    /// unchanged since `since`. A read made after this call holds memory as of this look or
    /// later. Memory without a write watch doesn't know.
    fn watch(&self, _address: u64, _length: u64, _since: Option<watch::Stamp>) -> watch::Watched {
        watch::Watched::unknown()
    }

    /// `watch` for each of one draw's looks (address, length, since), answered in order.
    /// Memory may make one report for nearby looks; only within one draw (docs/09 §6.2): never
    /// pass looks of two draws, or from both sides of a CPU-visible point, in one call.
    fn watch_many(&self, looks: &[(u64, u64, Option<watch::Stamp>)]) -> Vec<watch::Watched> {
        looks
            .iter()
            .map(|&(address, length, since)| self.watch(address, length, since))
            .collect()
    }
}

/// A registered display buffer: where its texels are and how they are stored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Surface {
    pub address: u64,
    pub width: u32,
    pub height: u32,
    /// Texels per row in memory (at least `width`).
    pub pitch: u32,
    /// The VideoOut pixel-format word, as the title passed it.
    pub pixel_format: u32,
    /// False for a linear surface, true for the display tiling mode.
    pub tiled: bool,
}

/// One submitted command buffer: its guest address and its size in bytes (0 when absent).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandBuffer {
    pub address: u64,
    pub bytes: u32,
}

/// Something the command stream asked the system to do once its packets had run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GraphicsEvent {
    /// An end-of-pipe interrupt: the GraphicsCore event `ident` fires on every queue that added it.
    EndOfPipe { ident: u64 },
}

pub trait GraphicsHost: Send + Sync {
    /// The surface is registered as a display buffer: the GPU may render to it, and a flip of it
    /// shows its contents.
    fn register_surface(&self, surface: &Surface) -> Result<(), RegistryError>;

    /// Shows a display buffer's current contents (`None`: a blank frame).
    fn present(
        &self,
        surface: Option<&Surface>,
        memory: &dyn GuestAccess,
    ) -> Result<(), RegistryError>;

    /// Shows what was rendered into a PS5 display buffer. False, and nothing is shown, when
    /// nothing was: only then may its memory be looked at. A host that cannot tell must not
    /// answer false, so the default is an error.
    fn present_rendered(&self, surface: &Surface) -> Result<bool, RegistryError> {
        let detail = format!(
            "this host does not say whether {:#x} was rendered",
            surface.address
        );
        Err(RegistryError::new(
            "Unimplemented",
            "a flip of a PS5 buffer",
            detail,
        ))
    }

    /// Executes submitted draw command buffers, each with its constant command buffer, in order.
    fn submit(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError>;

    /// Executes packets the driver itself owns: the hardware defaults it sends before a
    /// frame's first submitted buffer.
    fn execute(&self, words: &[u32], memory: &dyn GuestAccess) -> Result<(), RegistryError>;

    /// The frame's submits are over (`sceGnmSubmitDone`).
    fn frame_done(&self) -> Result<(), RegistryError>;
}
