use crate::services::{close_gate::CloseGate, platform::Presenter};
use front::model::{FrontHost, Key};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

pub(super) struct Window {
    pub send: mpsc::SyncSender<isize>,
    pub gate: Arc<CloseGate<Option<Presenter>>>,
    pub worker: Option<JoinHandle<Result<(), String>>>,
}

impl FrontHost for Window {
    fn focus_changed(&mut self, _: bool) {}
    fn key_down(&mut self, _: Key) {}
    fn button_changed(&mut self, _: &str, _: input::Button, _: bool) {}
    fn touch_changed(&mut self, _: u32, _: u32, _: bool) {}
    fn window_ready(&mut self, handle: isize) {
        self.send.send(handle).expect("window handle");
    }
    fn quit_requested(&mut self) {
        if self.worker.is_some() {
            return;
        }
        let gate = self.gate.clone();
        self.worker = Some(std::thread::spawn(move || {
            gate.close(|slot| {
                if let Some(presenter) = slot {
                    presenter.detach()?;
                }
                Ok(())
            })
            .map_err(|error| error.to_string())
        }));
    }
    fn close_ready(&mut self) -> Result<bool, String> {
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            self.worker
                .take()
                .expect("worker")
                .join()
                .expect("close worker")?;
            return Ok(true);
        }
        Ok(false)
    }
}

/// The host's reply contract (`front::services::reply`): the server writes one LF-terminated
/// reply, then disconnects. EOF, ERROR_BROKEN_PIPE (109) and ERROR_PIPE_NOT_CONNECTED (233)
/// end the read; only a non-empty reply ending in LF is complete. Any other error fails.
pub(super) fn reply(pipe: &mut impl std::io::Read, line: &str) -> String {
    let mut reply = Vec::new();
    let mut chunk = [0u8; 4096];
    let ended = loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break None,
            Ok(read) => reply.extend_from_slice(&chunk[..read]),
            Err(error) if matches!(error.raw_os_error(), Some(109 | 233)) => break Some(error),
            Err(error) => panic!("control reply to {line:?}: read failed: {error}"),
        }
    };
    let text = String::from_utf8(reply).expect("control reply is UTF-8");
    assert!(
        !text.trim().is_empty() && text.ends_with('\n'),
        "incomplete control reply to {line:?} ({} bytes, end {ended:?}): {text:?}",
        text.len()
    );
    text
}

struct Disconnecting(Vec<&'static [u8]>, i32);
impl std::io::Read for Disconnecting {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.0.is_empty() {
            return Err(std::io::Error::from_raw_os_error(self.1));
        }
        let part = self.0.remove(0);
        buffer[..part.len()].copy_from_slice(part);
        Ok(part.len())
    }
}

#[test]
fn reply_ends_at_disconnect_only_when_terminated() {
    for code in [109, 233] {
        let mut pipe = Disconnecting(vec![b"quit", b"ting\n"], code);
        assert_eq!(reply(&mut pipe, "quit"), "quitting\n");
    }
    let truncated = std::panic::catch_unwind(|| reply(&mut Disconnecting(vec![b"st"], 233), "x"));
    assert!(truncated.is_err());
    let other = std::panic::catch_unwind(|| reply(&mut Disconnecting(vec![b"ok\n"], 5), "x"));
    assert!(other.is_err());
}

pub(super) struct Watchdog(mpsc::Sender<()>, Option<JoinHandle<()>>);
impl Watchdog {
    pub fn start() -> Self {
        let (send, receive) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            if matches!(
                receive.recv_timeout(Duration::from_secs(150)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                eprintln!(
                    "P07a fixture watchdog: terminating owned PID {}",
                    std::process::id()
                );
                std::process::exit(98);
            }
        });
        Self(send, Some(worker))
    }
}
impl Drop for Watchdog {
    fn drop(&mut self) {
        let _ = self.0.send(());
        if let Some(worker) = self.1.take() {
            worker.join().expect("watchdog");
        }
    }
}
