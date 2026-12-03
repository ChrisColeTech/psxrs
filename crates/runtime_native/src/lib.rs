//! Execution substrate for the secondary native backend.

mod args;
pub mod constants;
mod dispatch;
mod error;
mod fault;
mod graphics;
pub mod model;
mod module_image;
mod package;
mod package_binding;
mod package_patch_validation;
mod package_process;
mod package_startup;
mod package_validation;
mod runtime;
mod runtime_real;
#[cfg(windows)]
mod runtime_threads;
mod runtime_validation;
pub mod services;
mod threads;

pub use args::{Args, NativeArgs, NativeReturn, SysvCallFrame, Value};
pub use dispatch::{EntryTable, HostFunction, RawDispatcher};
pub use error::RuntimeError;
pub use fault::{FaultKind, FaultReport, validate_fallbacks};
pub use graphics::GraphicsFactory;
pub use model::{
    AbiReport, AddressRange, ExceptionClass, NativeProbeReport, ProbeError, RedZoneReport,
    ReservationReport, TlsReport, VehReport,
};
pub use os::Vfs;
pub use os::register_startup;
pub use os::{Backend, Call, ImportTrace, Registry, RegistryError, TraceResult};
pub use package::{LoadedPackage, PackageFiles, load_package};
pub use runtime::{NativeRuntime, RunMetrics, RunReport, SyntheticHooks};
pub use services::{classify_illegal_instruction, classify_manifest_fallback, run_native_probe};
