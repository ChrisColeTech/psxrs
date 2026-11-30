//! Backend-neutral startup services and the sole HLE argument/dispatch boundary.

mod args;
mod guest_objects;
mod host_data;
mod host_data_table;
mod nid_names;
mod registry;
mod registry_error;
mod services;
mod startup;
mod startup_attributes;
mod startup_common_dialog;
mod startup_cond;
mod startup_condattr;
mod startup_file_io;
mod startup_files;
mod startup_flexible;
mod startup_heap_api;
mod startup_hle;
mod startup_libc;
mod startup_memory;
mod startup_mmap;
mod startup_modules;
mod startup_mutex;
mod startup_net;
mod startup_netctl;
mod startup_np;
mod startup_process;
mod startup_process_param;
mod startup_rwlock;
mod startup_save_data;
mod startup_signals;
mod startup_sync;
mod startup_sysmodule;
mod startup_system_service;
mod startup_thread_attributes;
mod startup_thread_records;
mod startup_threads;
mod startup_time;
mod startup_tls;
mod startup_user_service;
mod trace;

pub use args::{
    Args, Callback, GuestCall, GuestCallResult, GuestThreadContext, ReturnValue, Value,
};
pub use host_data::{HostDataInit, HostDataSymbol, symbol as host_data_symbol};
pub use host_data_table::SYMBOLS;
pub use nid_names::ps4_name;
pub use registry::{Call, HostFunction, LIFECYCLE_STOP, LifecycleStop, Registry};
pub use registry_error::RegistryError;
pub use startup::{GuestMemory, Process, Thread, Vfs};
pub use startup_files::register_files;
pub use startup_flexible::register_flexible_memory;
pub use startup_hle::register_startup;
pub use startup_modules::{ModuleRecord, register_modules};
pub use startup_process_param::register_process_parameters;
pub use trace::{Backend, ImportTrace, TraceResult};
