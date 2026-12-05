//! Short runs of psxrs-build that are waited for: `doctor`, `contract`, `info`.

use super::platform;
use crate::model::path_text::parent;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Runs `program` to its end or `timeout` (then kills it), stdout and stderr merged: (exit code,
/// output); None when it did not start or finish.
pub fn run_captured(
    program: &str,
    args: &[String],
    env: &[(String, String)],
    timeout: Duration,
) -> Option<(i32, String)> {
    let (reader, writer) = std::io::pipe().ok()?;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(parent(program))
        .stdin(Stdio::null())
        .stdout(writer.try_clone().ok()?)
        .stderr(writer);
    cmd.envs(env.iter().map(|(k, v)| (k, v)));
    platform::no_console(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    drop(cmd);
    let collector = std::thread::spawn(move || {
        let mut r = reader;
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).into_owned()
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Some((
                    status.code().unwrap_or(-1),
                    collector.join().unwrap_or_default(),
                ));
            }
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}
