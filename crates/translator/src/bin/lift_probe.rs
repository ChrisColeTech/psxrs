use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "usage: lift-probe benchmark";
const RELEASE_ONLY: &str = "benchmark requires a release build";

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() != Some("benchmark") {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    if cfg!(debug_assertions) {
        eprintln!("{RELEASE_ONLY}");
        return ExitCode::from(2);
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = Command::new("cargo")
        .current_dir(root)
        .args([
            "test",
            "--release",
            "-p",
            "psxrs-translator",
            "--test",
            "generated_c",
            "--",
            "--nocapture",
        ])
        .env("PSXRS_LIFT_PROBE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();
    match status {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(error) => {
            eprintln!("failed to run generated-C benchmark: {error}");
            ExitCode::from(1)
        }
    }
}
