//! Answers like psxrs-build (docs/03) for the process and CLI tests: `doctor`, `info <source>
//! --icon <png>`, `build`, and unless it is an old one (`psxrs::old()`), `contract` and `relink`
//! (psxrs.rs); `sleep` (running.rs). `FAKE_LINES`, `FAKE_SLEEP_MS`, `FAKE_FAIL`, `FAKE_CHILD`
//! shape a build (stream, cancel tests).

use std::io::Write;
use std::path::Path;

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1).cloned())
}

fn env_num(name: &str) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// The lift image psxrs-build writes: the runner on Windows, the dylib the player loads elsewhere
/// (docs/13 §4.6); mirrors the launcher's `constants::engine::PSXRS_IMAGE`.
const IMAGE: &str = if cfg!(windows) {
    "lift-image.exe"
} else {
    "lift-image.dylib"
};

/// As psxrs-build's lift build: the stages on stderr, the summary on stdout, then the player and
/// the lifted image and manifest in `<name>_data`, and the `@result` line.
fn build(args: &[String]) -> i32 {
    let (Some(dir), Some(name)) = (arg_after(args, "--outdir"), arg_after(args, "-o")) else {
        return 2;
    };
    if std::env::var("FAKE_CHILD").is_ok()
        && let Ok(me) = std::env::current_exe()
    {
        let _ = std::process::Command::new(me).arg("sleep").spawn();
    }
    for stage in ["load", "translate", "generate"] {
        eprintln!("@progress\t{stage}\t1\t1");
    }
    let lines = env_num("FAKE_LINES").max(3);
    let sleep = env_num("FAKE_SLEEP_MS");
    for i in 0..lines {
        eprintln!("@progress\tcompile\t{}\t{lines}", i + 1);
        println!("compile unit {i}");
        let _ = std::io::stdout().flush();
        if sleep > 0 {
            std::thread::sleep(std::time::Duration::from_millis(sleep));
        }
    }
    if std::env::var("FAKE_FAIL").is_ok() {
        eprintln!("psxrs-build: failed on purpose");
        println!("@result\terror\tfailed on purpose");
        return 1;
    }
    eprintln!("@progress\tlink\t1\t1");
    println!("backend: lift");
    let root = Path::new(&dir);
    let player = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let data = root.join(format!("{name}_data"));
    let made = std::fs::create_dir_all(&data).is_ok()
        && std::fs::write(root.join(&player), b"fake player").is_ok()
        && std::fs::write(data.join(IMAGE), b"fake image").is_ok()
        && std::fs::write(data.join("manifest.json"), b"{}").is_ok();
    println!("@result\tok\t{}", root.join(&player).display());
    if made { 0 } else { 1 }
}

#[path = "fake_engine/psxrs.rs"]
mod psxrs;
#[path = "fake_engine/running.rs"]
mod running;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("build") => build(&args),
        Some("sleep") => running::sleep(),
        _ => psxrs::main(&args),
    };
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}
