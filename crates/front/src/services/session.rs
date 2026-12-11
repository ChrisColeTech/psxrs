use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use crate::model::Status;
use crate::model::control::Request;
use crate::services::test_run::TestRun;

pub struct Session {
    pub logger: super::log::Logger,
    pub status: Arc<Status>,
    /// The control-pipe and input events are drained by the window's message loop; they exist
    /// only where that loop does (Win32 or AppKit, docs/13 §4.4).
    #[cfg(any(windows, target_os = "macos"))]
    pub commands: mpsc::Receiver<Request>,
    #[cfg(any(windows, target_os = "macos"))]
    pub input: mpsc::Receiver<input::Event>,
    pub monitor: input::Monitor,
    pub metrics: super::metrics::Metrics,
    #[cfg(any(windows, target_os = "macos"))]
    pub run_dir: PathBuf,
    pub config_path: PathBuf,
    /// A test run: its folder holds everything written, and no controller is read.
    #[cfg(any(windows, target_os = "macos"))]
    pub test: Option<Arc<TestRun>>,
}

/// The folder `name` asks for, unless a test run has its own.
fn asked(name: &str, test: Option<&Arc<TestRun>>) -> Option<PathBuf> {
    match test {
        Some(test) => Some(test.folder().to_path_buf()),
        None => std::env::var_os(name)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from),
    }
}

impl Session {
    /// The player's controller settings (nxrs's `button_layout`, `button_map`, `rumble`,
    /// `rumble_gain`, `rumble_min`) for every pad from now on, logged as nxrs logs them.
    pub fn configure_controls(&self, controls: &config::Controls) {
        use input::formats::layout;
        let (map, bad, error) = layout::build(&controls.button_layout, &controls.button_map);
        if bad > 0 {
            self.logger.line(&format!("input: {bad} rejected: {error}"));
        }
        let describe = layout::describe(&map);
        self.logger
            .line(&format!("input: button layout {describe}"));
        let rumble = input::formats::rumble::Rumble {
            on: controls.rumble,
            gain: controls.rumble_gain,
            min: controls.rumble_min,
        };
        self.logger.line(&format!(
            "input: rumble {} gain {:.2} min {:.2}",
            u8::from(rumble.on),
            rumble.gain,
            rumble.min
        ));
        self.monitor.configure(map, rumble);
    }

    pub fn start(
        data_dir: &Path,
        config: config::Config,
        backend: &str,
        test: Option<Arc<TestRun>>,
    ) -> Result<Self, String> {
        let run_dir =
            asked("PSXRS_RUN_DIR", test.as_ref()).unwrap_or_else(|| data_dir.to_path_buf());
        let run_dir = std::path::absolute(&run_dir).map_err(|error| error.to_string())?;
        std::fs::create_dir_all(&run_dir)
            .map_err(|error| format!("{}: create run directory: {error}", run_dir.display()))?;
        let logger = super::log::Logger::open(&run_dir.join(crate::constants::window::LOG_FILE))?;
        let size = (config.width, config.height);
        let status = Arc::new(Status::new(size, config.fullscreen, backend));
        for line in test.iter().flat_map(|test| test.lines()) {
            logger.line(&line);
        }
        let metrics_dir = asked("PSXRS_METRICS", test.as_ref()).unwrap_or_else(|| run_dir.clone());
        let metrics = super::metrics::Metrics::start(&metrics_dir, backend)?;
        let (command_sender, commands) = mpsc::channel();
        #[cfg(target_os = "macos")]
        super::platform::pipe::start(command_sender, logger.clone(), &run_dir);
        #[cfg(not(target_os = "macos"))]
        super::platform::pipe::start(command_sender, logger.clone());
        let (input_sender, input) = mpsc::channel();
        let pads = input::services::monitor::pads;
        let monitor = input::Monitor::start_with(input_sender, test.is_none(), pads);
        logger.line(crate::constants::window::LOG_STARTED);
        logger.line(&format!("backend: {backend}"));
        logger.line(&format!("metrics: {}", metrics.path().display()));
        Ok(Self {
            logger,
            status,
            #[cfg(any(windows, target_os = "macos"))]
            commands,
            #[cfg(any(windows, target_os = "macos"))]
            input,
            monitor,
            metrics,
            #[cfg(any(windows, target_os = "macos"))]
            run_dir,
            config_path: data_dir.join(crate::constants::window::CONFIG_FILE),
            #[cfg(any(windows, target_os = "macos"))]
            test,
        })
    }
}
