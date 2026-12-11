pub mod cache_record;
pub mod color_state;
pub mod descriptors;
mod dispatch;
mod draw;
pub mod draw_state;
pub mod gfx10;
pub mod pipeline_state;
mod registers;
pub mod stencil_state;
mod surface;
pub mod texture_format;
pub mod tiling;
pub mod words;

use std::time::Duration;

pub use dispatch::Dispatch;
pub use draw::{Draw, Indices};
pub use registers::Registers;
pub use surface::{DisplayFormat, SurfaceShape, fit};

#[derive(Debug)]
pub enum Error {
    Loader(String),
    Vulkan {
        operation: &'static str,
        code: i32,
    },
    Device {
        index: usize,
        reason: String,
    },
    Driver(String),
    /// Explicit lifecycle cancellation, not a Vulkan/driver failure or a successful frame.
    LifecycleStop(String),
    Shader(String),
    Request(String),
    /// A malformed command stream: the word offset of the packet and what is wrong with it.
    Command {
        offset: usize,
        reason: String,
    },
    /// Guest memory could not be read or written.
    Guest(String),
    /// Something the GPU stack does not do yet, named.
    Unsupported(String),
    /// A failure inside a submitted command buffer, with the buffer named.
    Submitted(String),
}

impl Error {
    pub fn into_registry(self, operation: &str) -> os::RegistryError {
        let kind = match self {
            Self::LifecycleStop(_) => os::LIFECYCLE_STOP,
            _ => crate::constants::HOST,
        };
        os::RegistryError::new(kind, operation, self.to_string())
    }

    pub fn command(offset: usize, reason: impl Into<String>) -> Self {
        Self::Command {
            offset,
            reason: reason.into(),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Loader(reason) => write!(formatter, "Vulkan loader: {reason}"),
            Self::Vulkan { operation, code } => {
                write!(formatter, "Vulkan {operation} failed with VkResult {code}")
            }
            Self::Device { index, reason } => {
                write!(formatter, "Vulkan physical device {index}: {reason}")
            }
            Self::Driver(reason) => write!(formatter, "Vulkan driver: {reason}"),
            Self::LifecycleStop(reason) => formatter.write_str(reason),
            Self::Shader(reason) => write!(formatter, "Vulkan shader module: {reason}"),
            Self::Request(reason) => write!(formatter, "GPU run request: {reason}"),
            Self::Command { offset, reason } => {
                write!(formatter, "PM4 packet at word {offset}: {reason}")
            }
            Self::Guest(reason) => write!(formatter, "guest memory: {reason}"),
            Self::Unsupported(what) => write!(formatter, "not supported yet: {what}"),
            Self::Submitted(what) => formatter.write_str(what),
        }
    }
}

impl std::error::Error for Error {}

impl From<String> for Error {
    fn from(reason: String) -> Self {
        Self::Submitted(reason)
    }
}

impl From<os::RegistryError> for Error {
    fn from(error: os::RegistryError) -> Self {
        match error.kind {
            os::LIFECYCLE_STOP => Self::LifecycleStop(error.to_string()),
            _ => Self::Guest(error.to_string()),
        }
    }
}

/// A full-screen draw: three vertices through `vertex` and `pixel`, sampling one RGBA8 texture
/// of `width` x `height` into a target of the same size.
#[derive(Clone, Copy, Debug)]
pub struct CopyRequest<'a> {
    pub vertex: &'a [u32],
    pub pixel: &'a [u32],
    pub image_binding: u32,
    pub sampler_binding: u32,
    pub width: u32,
    pub height: u32,
    pub texels: &'a [u8],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CopyReport {
    pub physical_device_index: usize,
    pub device_name: String,
    pub driver_version: u32,
    pub draw_time: Duration,
    /// The render target read back, RGBA8, row 0 first.
    pub pixels: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecutionReport {
    pub physical_device_index: usize,
    pub device_name: String,
    pub driver_version: u32,
    pub dispatch_time: Duration,
    pub values: Vec<u32>,
}
