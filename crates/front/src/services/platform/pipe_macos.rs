//! The control pipe on macOS: a Unix-domain socket at `<run dir>/psxrs_ctl_<pid>.sock`,
//! replacing the Windows named pipe and keeping the exact grammar in the portable
//! `services/control.rs` (docs/13 §4.4). An over-long `sun_path` falls back to a short fixed
//! folder under `/tmp`, created 0700, and the run log names the path used.

use std::io::Read;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, sync_channel};

use crate::constants::control;
use crate::model::control::Request;
use crate::services::log::Logger;

/// `sun_path` holds at most this many bytes (including the NUL) on macOS; a longer path must
/// fall back to the short fixed folder.
const SUN_PATH_BYTES: usize = 104;
const FALLBACK_DIR: &str = "/tmp/psxrs";
const READ_LIMIT: usize = 65_536;

/// The run dir's socket, or the short fixed one for an over-long path. Clients find it by PID
/// either way.
fn socket_path(run_dir: &Path, pid: u32) -> PathBuf {
    let name = format!("psxrs_ctl_{pid}.sock");
    let beside = run_dir.join(&name);
    if beside.as_os_str().as_encoded_bytes().len() >= SUN_PATH_BYTES {
        Path::new(FALLBACK_DIR).join(name)
    } else {
        beside
    }
}

pub fn start(sender: Sender<Request>, logger: Logger, run_dir: &Path) {
    let pid = std::process::id();
    let path = socket_path(run_dir, pid);
    logger.line(&format!("control socket: {}", path.display()));
    let _ = std::thread::Builder::new()
        .name("control socket".to_string())
        .spawn(move || serve(path, sender, logger));
}

fn serve(path: PathBuf, sender: Sender<Request>, logger: Logger) {
    // A stale socket from an earlier run with this PID is removed; the bind then succeeds.
    let _ = std::fs::remove_file(&path);
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            logger.line("[RED] control socket: could not create its directory");
            return;
        }
        // The short fallback folder is private (0700): only its owner connects to the socket.
        let _ =
            std::fs::set_permissions(parent, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    }
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(error) => {
            logger.line(&format!("[RED] control socket: bind failed: {error}"));
            return;
        }
    };
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let request_sender = sender.clone();
                let request_log = logger.clone();
                let _ = std::thread::Builder::new()
                    .name("control request".to_string())
                    .spawn(move || handle_request(stream, request_sender, request_log));
            }
            Err(_) => return,
        }
    }
}

fn handle_request(mut stream: UnixStream, sender: Sender<Request>, logger: Logger) {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 4096];
    while bytes.len() < READ_LIMIT && !bytes.contains(&b'\n') {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => bytes.extend_from_slice(&buffer[..count]),
        }
    }
    let line = String::from_utf8_lossy(&bytes);
    let line = line.lines().next().unwrap_or("").trim();
    logger.line(&format!("ctl: {line}"));
    let reply = match crate::services::control::parse(line) {
        Ok(command) => exchange(command, &sender),
        Err(error) => format!("error: {error}\n"),
    };
    if let Err(error) = crate::services::reply::write(&mut stream, &reply) {
        logger.line(&format!("{}: {error}", control::REPLY_IO));
    }
    // A write shutdown signals EOF: the client reads until it, matching the Windows pipe's
    // disconnect after one reply.
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

fn exchange(command: crate::model::control::Command, sender: &Sender<Request>) -> String {
    let followup = crate::services::control::followup(&command);
    let (reply_sender, reply_receiver) = sync_channel(1);
    if sender
        .send(Request {
            command,
            reply: reply_sender,
        })
        .is_err()
    {
        return "error: shell is closing\n".to_string();
    }
    if let Some((delay, command)) = followup {
        let sender = sender.clone();
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            let (reply, _) = sync_channel(1);
            let _ = sender.send(Request { command, reply });
        });
    }
    reply_receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap_or_else(|_| "error: command timed out\n".to_string())
}

#[cfg(test)]
mod tests {
    use super::socket_path;

    #[test]
    fn a_short_run_dir_keeps_the_socket_beside_it() {
        let run = std::path::Path::new("/games/FirstLight/FirstLight_data.host");
        assert_eq!(socket_path(run, 42), run.join("psxrs_ctl_42.sock"));
    }

    #[test]
    fn an_over_long_path_falls_back_to_the_short_folder() {
        let deep = "x/".repeat(200);
        let run = std::path::PathBuf::from(format!("/games/{deep}/data.host"));
        let fallback = socket_path(&run, 7);
        assert_eq!(
            fallback,
            std::path::Path::new("/tmp/psxrs/psxrs_ctl_7.sock")
        );
    }
}
