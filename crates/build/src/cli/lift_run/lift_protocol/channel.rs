use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{ChildStdin, ChildStdout};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RESPONSE_TIMEOUT: Duration = Duration::from_secs(30);
type Reply = Result<String, String>;
type Pending = BTreeMap<u64, Sender<Reply>>;
type SharedPending = Arc<Mutex<Pending>>;

pub(super) enum Event {
    Request(String),
    PeerExit,
    Error(String),
    /// An import failed (`faults`): the run ends with this error.
    Fault(String),
}

impl Event {
    pub(super) fn fault(self) -> Option<String> {
        match self {
            Self::Fault(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub(super) struct Channel {
    input: Arc<Mutex<dyn Write + Send>>,
    pending: SharedPending,
    next: Arc<AtomicU64>,
}

impl Channel {
    /// The channel to a guest, reading what it writes; everything that is not an answer goes to
    /// `events`.
    pub(super) fn new(input: ChildStdin, output: ChildStdout, events: Sender<Event>) -> Self {
        Self::over(input, output, events)
    }

    /// The same over any pair of pipe ends (a test's guest is a thread, not a process).
    pub(super) fn over(
        input: impl Write + Send + 'static,
        output: impl Read + Send + 'static,
        events: Sender<Event>,
    ) -> Self {
        let pending = Arc::new(Mutex::new(BTreeMap::new()));
        let reader_pending = Arc::clone(&pending);
        std::thread::spawn(move || read_frames(output, reader_pending, events));
        Self {
            input: Arc::new(Mutex::new(input)),
            pending,
            next: Arc::new(AtomicU64::new(1)),
        }
    }

    pub(super) fn respond(&self, request: u64, value: &str) -> Result<(), String> {
        self.write(&format!("RES {request:x} {value}"))
    }

    pub(super) fn transact(&self, thread: u64, command: &str) -> Result<String, String> {
        let request = self.next.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = mpsc::channel();
        self.pending
            .lock()
            .map_err(|_| "lift protocol pending lock poisoned".to_owned())?
            .insert(request, sender);
        if let Err(error) = self.write(&format!("REQ {request:x} {thread:x} {command}")) {
            self.remove(request);
            return Err(error);
        }
        match receiver.recv_timeout(RESPONSE_TIMEOUT) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.remove(request);
                Err(format!("lift protocol request {request:#x} timed out"))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err(format!("lift protocol request {request:#x} lost its peer"))
            }
        }
    }

    fn write(&self, line: &str) -> Result<(), String> {
        let mut input = self
            .input
            .lock()
            .map_err(|_| "lift protocol writer lock poisoned".to_owned())?;
        writeln!(input, "{line}")
            .and_then(|_| input.flush())
            .map_err(|error| error.to_string())
    }

    fn remove(&self, request: u64) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(&request);
        }
    }
}

fn read_frames(output: impl Read, pending: SharedPending, events: Sender<Event>) {
    let mut output = BufReader::new(output);
    loop {
        let mut line = String::new();
        match output.read_line(&mut line) {
            Ok(0) => {
                // First: a call that loses its guest is not why the guest went away.
                let _ = events.send(Event::PeerExit);
                fail_pending(&pending, "lift peer exited");
                return;
            }
            Ok(_) => dispatch(line.trim_end(), &pending, &events),
            Err(error) => {
                fail_pending(&pending, &error.to_string());
                let _ = events.send(Event::Error(error.to_string()));
                return;
            }
        }
    }
}

fn dispatch(line: &str, pending: &Mutex<Pending>, events: &Sender<Event>) {
    if let Some(rest) = line.strip_prefix("RES ") {
        let mut fields = rest.splitn(2, ' ');
        let request = fields
            .next()
            .and_then(|value| u64::from_str_radix(value, 16).ok());
        let value = fields.next().map(str::to_owned);
        if let (Some(request), Some(value)) = (request, value)
            && let Ok(mut values) = pending.lock()
            && let Some(sender) = values.remove(&request)
        {
            let _ = sender.send(Ok(value));
            return;
        }
        let _ = events.send(Event::Error(format!("malformed lift response: {line}")));
    } else {
        super::transit::read(line);
        let _ = events.send(Event::Request(line.to_owned()));
    }
}

fn fail_pending(pending: &Mutex<Pending>, detail: &str) {
    if let Ok(mut values) = pending.lock() {
        for (_, sender) in std::mem::take(&mut *values) {
            let _ = sender.send(Err(detail.to_owned()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responses_are_routed_by_request_id_out_of_order() {
        let pending = Mutex::new(BTreeMap::new());
        let (first_sender, first) = mpsc::channel();
        let (second_sender, second) = mpsc::channel();
        pending.lock().expect("pending").insert(1, first_sender);
        pending.lock().expect("pending").insert(2, second_sender);
        let (events, receiver) = mpsc::channel();

        dispatch("RES 2 second", &pending, &events);
        dispatch("RES 1 first", &pending, &events);

        assert_eq!(first.recv().expect("first").expect("value"), "first");
        assert_eq!(second.recv().expect("second").expect("value"), "second");
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn peer_failure_completes_every_waiter() {
        let pending = Mutex::new(BTreeMap::new());
        let (first_sender, first) = mpsc::channel();
        let (second_sender, second) = mpsc::channel();
        pending.lock().expect("pending").insert(1, first_sender);
        pending.lock().expect("pending").insert(2, second_sender);

        fail_pending(&pending, "peer exited");

        assert_eq!(
            first.recv().expect("first").expect_err("error"),
            "peer exited"
        );
        assert_eq!(
            second.recv().expect("second").expect_err("error"),
            "peer exited"
        );
        assert!(pending.lock().expect("pending").is_empty());
    }
}
