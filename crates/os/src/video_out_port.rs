//! The one VideoOut port (the main bus) and the service around it: buffer slots and attribute
//! groups, the flip and vblank statuses, the flips waiting for a vblank, the queues that asked
//! for flip and vblank events, and the guest page that holds the sixteen buffer labels.
//! reference-matched: shadPS4Plus `videoout/driver.h:19-60` (the port's fields, handle 1,
//! 16 buffers in 4 groups), `video_out.h:74-112` (status layouts), `buffer.h:52-73`.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::graphics_host::{GraphicsHost, GuestAccess, Surface};
use crate::startup_hle::KernelServices;
use crate::video_out_constants::{BUFFERS, GROUPS, HEIGHT, WIDTH};
use crate::{RegistryError, startup_process_time};

/// What only a group of PS5 display buffers has (`ps5_hle/display_buffers.rs`), as registered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Ps5Display {
    pub(crate) pixel_format: u64,
    pub(crate) tiling_mode: u32,
    pub(crate) option: u64,
    pub(crate) dcc_control: u32,
    pub(crate) dcc_clear_color: u64,
}

/// The host's record of a buffer group: the fields of the `SceVideoOutBufferAttribute` it was
/// registered with (40 bytes in guest memory, only ever read from there).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Attribute {
    /// Not part of the guest's attribute: present when the group is PS5 buffers.
    pub(crate) ps5: Option<Ps5Display>,
    pub(crate) pixel_format: u32,
    pub(crate) tiling_mode: i32,
    pub(crate) aspect_ratio: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pitch: u32,
    pub(crate) option: u32,
    pub(crate) reserved0: u32,
    pub(crate) reserved1: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PendingFlip {
    pub(crate) index: i32,
    pub(crate) argument: i64,
    pub(crate) end_of_pipe: bool,
}

pub(crate) struct Port {
    pub(crate) open: bool,
    pub(crate) flip_rate: i32,
    pub(crate) previous: i32,
    /// Per slot: the group it belongs to and its guest address.
    pub(crate) slots: [Option<(usize, u64)>; BUFFERS],
    pub(crate) groups: [Option<Attribute>; GROUPS],
    pub(crate) flip_count: u64,
    pub(crate) flip_time: u64,
    pub(crate) flip_tsc: u64,
    pub(crate) flip_argument: i64,
    pub(crate) submit_tsc: u64,
    pub(crate) gpu_queued: i32,
    pub(crate) current: i32,
    pub(crate) pending: VecDeque<PendingFlip>,
    /// Flips handed to a host that presents on its own thread, not presented yet: they count
    /// as pending (`video_out_flip::submit`).
    pub(crate) presenting: usize,
    pub(crate) vblank_count: u64,
    pub(crate) vblank_time: u64,
    pub(crate) vblank_tsc: u64,
    /// The handles of the queues that added the event.
    pub(crate) flip_queues: Vec<u64>,
    pub(crate) vblank_queues: Vec<u64>,
    /// Guest address of the label page (0 until the port is first opened).
    pub(crate) labels: u64,
    pub(crate) ticking: bool,
    pub(crate) pacer: crate::video_out_flip::pacing::Pacer,
    /// `sceVideoOutSetGlobalBlendSpace`'s space and option, kept (nothing is blended).
    pub(crate) blend_space: (u32, u32),
    /// The gamma a colour setting applied (`video_out_color`); the host applies it when it can.
    pub(crate) gamma: f32,
    /// The display mode the title is told of, width and height (`video_out_display`).
    pub(crate) display: (u32, u32),
}

impl Default for Port {
    fn default() -> Self {
        Self {
            open: false,
            flip_rate: 0,
            previous: -1,
            slots: [None; BUFFERS],
            groups: [None; GROUPS],
            flip_count: 0,
            flip_time: 0,
            flip_tsc: 0,
            flip_argument: -1,
            submit_tsc: 0,
            gpu_queued: 0,
            current: -1,
            pending: VecDeque::new(),
            presenting: 0,
            vblank_count: 0,
            vblank_time: 0,
            vblank_tsc: 0,
            flip_queues: Vec::new(),
            vblank_queues: Vec::new(),
            labels: 0,
            ticking: false,
            pacer: Default::default(),
            blend_space: (0, 0),
            gamma: 1.0,
            display: (WIDTH, HEIGHT),
        }
    }
}

impl Port {
    pub(crate) fn registered(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// The surface behind a registered slot.
    pub(crate) fn surface(&self, index: usize) -> Option<Surface> {
        let (group, address) = (*self.slots.get(index)?)?;
        let attribute = self.groups.get(group).copied().flatten()?;
        Some(Surface {
            address,
            width: attribute.width,
            height: attribute.height,
            pitch: attribute.pitch,
            pixel_format: attribute.pixel_format,
            tiled: attribute.tiling_mode == 0,
        })
    }
}

pub(crate) struct Service {
    port: Mutex<Port>,
    /// Notified at every vblank and at every label change.
    pub(crate) changed: Condvar,
    pub(crate) host: Arc<dyn GraphicsHost>,
    pub(crate) memory: Arc<dyn GuestAccess>,
    pub(crate) kernel: KernelServices,
}

pub(crate) type State = Arc<Service>;

impl Service {
    pub(crate) fn new(
        host: Arc<dyn GraphicsHost>,
        memory: Arc<dyn GuestAccess>,
        kernel: KernelServices,
    ) -> State {
        Arc::new(Self {
            port: Mutex::default(),
            changed: Condvar::new(),
            host,
            memory,
            kernel,
        })
    }

    pub(crate) fn port(&self) -> Result<MutexGuard<'_, Port>, RegistryError> {
        self.port
            .lock()
            .map_err(|_| RegistryError::new("libSceVideoOut", "port", "lock poisoned"))
    }

    /// Writes one buffer label (a `u64` in the guest's label page) and wakes label waiters.
    pub(crate) fn set_label(
        &self,
        port: &Port,
        index: i32,
        value: u64,
    ) -> Result<(), RegistryError> {
        if port.labels == 0 || !(0..BUFFERS as i32).contains(&index) {
            return Ok(());
        }
        self.memory
            .write(port.labels + index as u64 * 8, &value.to_le_bytes())?;
        self.changed.notify_all();
        Ok(())
    }
}

/// Whether an import's 32-bit handle argument names the port.
pub(crate) fn is_port(args: &dyn crate::Args, index: usize) -> bool {
    args.integer(index).unwrap_or(0) as u32 == crate::video_out_constants::HANDLE as u32
}

/// Microseconds since the process started: the clock `sceKernelGetProcessTime` reads.
pub(crate) fn process_time() -> u64 {
    startup_process_time::process_micros()
}
