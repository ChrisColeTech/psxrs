use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::model::Status;

pub struct Metrics {
    file: std::fs::File,
    path: PathBuf,
    last_time: f64,
    last_cpu: f64,
}

impl Metrics {
    pub fn start(directory: &Path, backend: &str) -> Result<Self, String> {
        std::fs::create_dir_all(directory).map_err(|error| {
            format!("{}: create metrics directory: {error}", directory.display())
        })?;
        let path = directory.join(format!("metrics-{}.csv", std::process::id()));
        let mut file = std::fs::File::create(&path)
            .map_err(|error| format!("{}: create metrics: {error}", path.display()))?;
        writeln!(file, "#backend={backend},gpu=see gpu_available column")
            .map_err(|error| format!("{}: write metrics metadata: {error}", path.display()))?;
        writeln!(
            file,
            "#seconds,frames,fps,cpu_percent,private_mb,xmon,lifecycle,input_events,focused,fullscreen,window_width,window_height,captures,touch,game_available,gpu_available"
        )
        .map_err(|error| format!("{}: write metrics header: {error}", path.display()))?;
        Ok(Self {
            file,
            path,
            last_time: 0.0,
            last_cpu: crate::services::platform::process::cpu_seconds(),
        })
    }

    pub fn tick(&mut self, status: &Arc<Status>) {
        let now = status.seconds();
        let cpu = crate::services::platform::process::cpu_seconds();
        let elapsed = (now - self.last_time).max(0.001);
        let cpu_percent = (cpu - self.last_cpu) / elapsed * 100.0;
        let row = format!(
            "{now:.1},{},{:.1},{cpu_percent:.1},{:.1},0,{},{},{},{},{},{},{},{},{},{}",
            status.frames.load(Ordering::Acquire),
            status.fps(),
            crate::services::platform::process::private_mb(),
            u8::from(!status.closing.load(Ordering::Acquire)),
            status.input_events.load(Ordering::Acquire),
            u8::from(status.focused.load(Ordering::Acquire)),
            u8::from(status.fullscreen.load(Ordering::Acquire)),
            status.width.load(Ordering::Acquire),
            status.height.load(Ordering::Acquire),
            status.captures.load(Ordering::Acquire),
            u8::from(status.touch_down.load(Ordering::Acquire)),
            u8::from(status.backend != "shell"),
            u8::from(status.gpu_available.load(Ordering::Acquire)),
        );
        let _ = writeln!(self.file, "{row}");
        let _ = self.file.flush();
        self.last_time = now;
        self.last_cpu = cpu;
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}
