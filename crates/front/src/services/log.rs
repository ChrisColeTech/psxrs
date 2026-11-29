use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Logger {
    file: Arc<Mutex<std::fs::File>>,
    started: std::time::Instant,
}

impl Logger {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = std::fs::File::create(path)
            .map_err(|error| format!("{}: create run log: {error}", path.display()))?;
        Ok(Self {
            file: Arc::new(Mutex::new(file)),
            started: std::time::Instant::now(),
        })
    }

    pub fn line(&self, text: &str) {
        let line = format!(
            "[front {:8.2}] {text}\n",
            self.started.elapsed().as_secs_f64()
        );
        match self.file.lock() {
            Ok(mut file) => {
                let _ = file.write_all(line.as_bytes());
                let _ = file.flush();
            }
            Err(poisoned) => {
                let mut file = poisoned.into_inner();
                let _ = file.write_all(line.as_bytes());
                let _ = file.flush();
            }
        }
    }
}
