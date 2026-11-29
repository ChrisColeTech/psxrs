use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub struct Status {
    started: std::time::Instant,
    pub focused: AtomicBool,
    pub fullscreen: AtomicBool,
    pub width: AtomicU32,
    pub height: AtomicU32,
    pub input_events: AtomicU64,
    pub captures: AtomicU64,
    pub touch_down: AtomicBool,
    pub closing: AtomicBool,
}

impl Status {
    pub fn new(width: u32, height: u32, fullscreen: bool) -> Self {
        Self {
            started: std::time::Instant::now(),
            focused: AtomicBool::new(false),
            fullscreen: AtomicBool::new(fullscreen),
            width: AtomicU32::new(width),
            height: AtomicU32::new(height),
            input_events: AtomicU64::new(0),
            captures: AtomicU64::new(0),
            touch_down: AtomicBool::new(false),
            closing: AtomicBool::new(false),
        }
    }

    pub fn seconds(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    pub fn text(&self, devices: &[String]) -> String {
        format!(
            "backend shell\nlifecycle {}\nseconds {:.1}\nframe 0\nframes_reason runtime unavailable\n\
             gpu_reason runtime unavailable\nfocused {}\nfullscreen {}\nwindow {}x{}\ninput_events {}\n\
             touch {}\ncaptures {}\npads {}\n",
            if self.closing.load(Ordering::Acquire) {
                "closing"
            } else {
                "running"
            },
            self.seconds(),
            u8::from(self.focused.load(Ordering::Acquire)),
            u8::from(self.fullscreen.load(Ordering::Acquire)),
            self.width.load(Ordering::Acquire),
            self.height.load(Ordering::Acquire),
            self.input_events.load(Ordering::Acquire),
            u8::from(self.touch_down.load(Ordering::Acquire)),
            self.captures.load(Ordering::Acquire),
            if devices.is_empty() {
                "none".to_string()
            } else {
                devices.join(" | ")
            }
        )
    }
}
