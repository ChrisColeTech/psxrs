//! The boundary between the system libraries and the GPU stack. `os` cannot name the `gpu` crate
//! (docs/00 section 1: `gpu` depends on `os`), so the VideoOut and GnmDriver families talk to it
//! through `GraphicsHost`, which `gpu` implements and the runner wires in. `GuestAccess` is guest
//! memory outside an import call: the GPU reads surfaces and command buffers through it, and the
//! vblank thread writes the buffer labels.

pub mod mapper;
pub mod sections;
pub mod watch;

use crate::RegistryError;

/// Guest memory by guest address, usable from any thread at any time.
pub trait GuestAccess: Send + Sync {
    /// Diagnostic snapshot only. Never grants permission, takes a ticket or waits for work.
    fn release_snapshot(&self, _at: u64) -> &'static str {
        "unsupported"
    }

    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError>;
    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError>;

    /// Prepare an aligned host release without touching the destination or holding a lock
    /// across completion. None means unsupported: use the ordinary synchronous path. An
    /// implementing backend must reject lost authority (including revoke then restore) and
    /// replacement, serialize the single store with mapping changes and update its watch.
    /// Neither preparation nor publication errors permit a fallback write.
    fn release_word(&self, _at: u64) -> Result<Option<sections::ReleaseWord<'_>>, RegistryError> {
        Ok(None)
    }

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

    /// After a look at `[address, address + length)` that was not "unchanged": the byte ranges
    /// in it written since the look `since` (page-aligned, clipped, in order). A copy read after
    /// `since`, with these ranges read again after the new look, equals a full read after it.
    /// `None`: memory can't say, so read the whole range.
    fn written_since(
        &self,
        _address: u64,
        _length: u64,
        _since: watch::Stamp,
    ) -> Option<Vec<(u64, u64)>> {
        None
    }

    /// The sections guest memory lives in, when it is kept as sections.
    fn sections(&self) -> Option<&dyn sections::GuestSections> {
        None
    }

    /// The sections, for a caller that will touch only `[address, address + length)`: memory
    /// that orders its own pending writes need settle only those that reach the range.
    fn sections_for(&self, _address: u64, _length: u64) -> Option<&dyn sections::GuestSections> {
        self.sections()
    }

    /// For device work that only reads `[address, address + length)` and is sent after this
    /// call: has `queue` put each pending 32-bit write that reaches the range (address, word)
    /// on the device's queue ahead of that work, in order, in place of settling them. False
    /// when one can't be, or `queue` refuses one: the caller takes `sections_for`.
    fn queue_pending(
        &self,
        _address: u64,
        _length: u64,
        _queue: &mut dyn FnMut(u64, u32) -> bool,
    ) -> bool {
        false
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

/// Where a host that runs command buffers later raises their events, in order.
pub type GraphicsEvents =
    std::sync::Arc<dyn Fn(GraphicsEvent) -> Result<(), RegistryError> + Send + Sync>;

/// What runs once a queued present has happened, given its answer; its own answer is the
/// flip's.
pub type Presented = Box<dyn FnOnce(Result<(), RegistryError>) -> Result<(), RegistryError> + Send>;

pub trait GraphicsHost: Send + Sync {
    /// The surface is registered as a display buffer: the GPU may render to it, and a flip of it
    /// shows its contents.
    fn register_surface(&self, surface: &Surface) -> Result<(), RegistryError>;

    /// Where events go from now on. A host that runs submits after they return (docs/12 F1)
    /// raises their events here and returns none from `submit`; the default keeps returning
    /// them, and they are raised by the caller.
    fn attach_events(&self, _events: GraphicsEvents) {}

    /// Shows a display buffer as `present` does, then runs `then` with the answer. A host that
    /// queues its work may do both later, after everything submitted before: `then` runs on
    /// the host's thread, and a failure is answered by a later call. The default presents now
    /// and answers `then`'s answer.
    fn present_then(
        &self,
        surface: Option<&Surface>,
        memory: &dyn GuestAccess,
        then: Presented,
    ) -> Result<(), RegistryError> {
        then(self.present(surface, memory))
    }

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
