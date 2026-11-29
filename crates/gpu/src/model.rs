use std::time::Duration;

#[derive(Debug)]
pub enum Error {
    Loader(String),
    Vulkan { operation: &'static str, code: i32 },
    Device { index: usize, reason: String },
    Driver(String),
    Shader(String),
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
            Self::Shader(reason) => write!(formatter, "Vulkan shader module: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecutionReport {
    pub physical_device_index: usize,
    pub device_name: String,
    pub driver_version: u32,
    pub dispatch_time: Duration,
    pub values: Vec<u32>,
}
