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
    pub gpu_available: AtomicBool,
    /// the frames the run has shown, and its frames per second (the bits of an f64)
    pub frames: AtomicU64,
    fps: AtomicU64,
    /// `shell` (the developer window) or the backend running the game (`lift`)
    pub backend: String,
}

impl Status {
    pub fn new((width, height): (u32, u32), fullscreen: bool, backend: &str) -> Self {
        Self {
            backend: backend.to_string(),
            started: std::time::Instant::now(),
            focused: AtomicBool::new(false),
            fullscreen: AtomicBool::new(fullscreen),
            width: AtomicU32::new(width),
            height: AtomicU32::new(height),
            input_events: AtomicU64::new(0),
            captures: AtomicU64::new(0),
            touch_down: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            gpu_available: AtomicBool::new(false),
            frames: AtomicU64::new(0),
            fps: AtomicU64::new(0),
        }
    }

    pub fn fps(&self) -> f64 {
        f64::from_bits(self.fps.load(Ordering::Acquire))
    }

    pub fn set_fps(&self, fps: f64) {
        self.fps.store(fps.to_bits(), Ordering::Release);
    }

    pub fn seconds(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    pub fn text(&self, devices: &[String]) -> String {
        let frames = self.frames.load(Ordering::Acquire);
        format!(
            "backend {}\nlifecycle {}\nseconds {:.1}\nframe {frames}\nfps {:.1}\nframes_reason {}\n\
             gpu_available {}\nfocused {}\nfullscreen {}\nwindow {}x{}\ninput_events {}\n\
             touch {}\ncaptures {}\npads {}\n",
            self.backend,
            if self.closing.load(Ordering::Acquire) {
                "closing"
            } else {
                "running"
            },
            self.seconds(),
            self.fps(),
            match frames {
                0 => "no frame has been shown",
                _ => "none",
            },
            u8::from(self.gpu_available.load(Ordering::Acquire)),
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
