//! Starting a guest process and reaching its memory from the host, as `lift-run` does: its own
//! handle to the process, `ReadProcessMemory`, `NtWriteVirtualMemory`, and here also
//! `NtGetWriteWatch` on that handle.

use std::os::windows::io::AsRawHandle;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::shared::{self, Control};
use crate::sys::{Handle, Process};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub struct Settings {
    pub reserve: u64,
    pub area: u64,
    pub writers: u32,
    pub kind: u32,
    pub jitter: u32,
}

pub struct Guest {
    child: Child,
    pub process: Process,
    pub control: &'static Control,
    pub base: u64,
    pub size: u64,
}

impl Guest {
    pub fn start(settings: &Settings) -> Result<Guest, String> {
        Self::launch(settings, false)
    }

    /// A guest whose reservation has no write watch, as today's runner makes it.
    pub fn start_plain(settings: &Settings) -> Result<Guest, String> {
        Self::launch(settings, true)
    }

    fn launch(settings: &Settings, plain: bool) -> Result<Guest, String> {
        let id = std::process::id() * 64 + NEXT.fetch_add(1, Ordering::SeqCst);
        let control = shared::map(id, true).ok_or("no section")?;
        control.plain.store(u32::from(plain), Ordering::SeqCst);
        control.writers.store(settings.writers, Ordering::SeqCst);
        control.kind.store(settings.kind, Ordering::SeqCst);
        control.jitter.store(settings.jitter, Ordering::SeqCst);
        let me = std::env::current_exe().map_err(|error| error.to_string())?;
        let child = Command::new(me)
            .args(["guest", &id.to_string(), &settings.reserve.to_string()])
            .arg(settings.area.to_string())
            .spawn()
            .map_err(|error| error.to_string())?;
        let process = Process(child.as_raw_handle() as Handle);
        let mut guest = Guest {
            child,
            process,
            control,
            base: 0,
            size: settings.area,
        };
        loop {
            let area = control.area.load(Ordering::SeqCst);
            if area == u64::MAX {
                return Err("the guest could not reserve its memory".to_owned());
            }
            if area != 0 {
                guest.base = area;
                return Ok(guest);
            }
            if let Ok(Some(status)) = guest.child.try_wait() {
                return Err(format!("the guest ended: {status}"));
            }
            std::thread::yield_now();
        }
    }

    pub fn stores(&self) -> u64 {
        self.control
            .stores
            .iter()
            .map(|count| count.load(Ordering::Relaxed))
            .sum()
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        self.control.quit.store(1, Ordering::SeqCst);
        let _ = self.child.wait();
    }
}
