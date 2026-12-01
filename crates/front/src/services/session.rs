use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use crate::model::Status;
use crate::model::control::Request;

pub struct Session {
    pub logger: super::log::Logger,
    pub status: Arc<Status>,
    pub commands: mpsc::Receiver<Request>,
    pub input: mpsc::Receiver<input::Event>,
    pub monitor: input::Monitor,
    pub metrics: super::metrics::Metrics,
    pub run_dir: PathBuf,
}

impl Session {
    pub fn start(data_dir: &Path, config: config::Config, backend: &str) -> Result<Self, String> {
        let run_dir = std::env::var_os("PSXRS_RUN_DIR")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.to_path_buf());
        std::fs::create_dir_all(&run_dir)
            .map_err(|error| format!("{}: create run directory: {error}", run_dir.display()))?;
        let logger = super::log::Logger::open(&run_dir.join(crate::constants::window::LOG_FILE))?;
        let size = (config.width, config.height);
        let status = Arc::new(Status::new(size, config.fullscreen, backend));
        let metrics_dir = std::env::var_os("PSXRS_METRICS")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| run_dir.clone());
        let metrics = super::metrics::Metrics::start(&metrics_dir)?;
        let (command_sender, commands) = mpsc::channel();
        super::platform::pipe::start(command_sender, logger.clone());
        let (input_sender, input) = mpsc::channel();
        let monitor = input::Monitor::start(input_sender);
        logger.line(crate::constants::window::LOG_STARTED);
        logger.line(&format!("backend: {backend} (GPU unavailable)"));
        logger.line(&format!("metrics: {}", metrics.path().display()));
        Ok(Self {
            logger,
            status,
            commands,
            input,
            monitor,
            metrics,
            run_dir,
        })
    }
}
