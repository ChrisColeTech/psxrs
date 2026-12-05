// The launcher is a GUI program on Windows: no console window of its own.
#![cfg_attr(windows, windows_subsystem = "windows")]

//! `psxrs`: parses the command line and runs the launcher; its exit code is the outcome.

fn main() {
    let log = psxrs_launcher::services::startup_log::note;
    log(&format!(
        "start {} {:?}",
        env!("PSXRS_VERSION"),
        std::env::args_os().collect::<Vec<_>>()
    ));
    // run from a terminal, the command-line verbs print there
    psxrs_launcher::services::platform::attach_console();
    psxrs_launcher::services::platform::report_panics();
    psxrs_launcher::services::gpu_log::forward_log();
    let code = match psxrs_launcher::cli::parse_from(std::env::args_os()) {
        Ok(options) => psxrs_launcher::cli::run(options),
        Err(e) => {
            let _ = e.print();
            if e.use_stderr() { 2 } else { 0 }
        }
    };
    log(&format!("exit {code}"));
    std::process::exit(code);
}
