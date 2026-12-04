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
