use super::*;
use crate::constants::opcodes::{RELEASE_MEMORY, WAIT_REGISTER_OR_MEMORY};
use crate::services::completion::{Completion, Done};
use crate::services::executor::DeviceWrites;
use crate::{Draw, Executor, Registers};
use os::{GuestAccess, RegistryError};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

const AT: u64 = 0x4000;
const BODY: [u32; 6] = [0x62f, 0x2300_0000, AT as u32, 0, 99, 0];

#[derive(Default)]
struct Probe {
    word: AtomicU32,
    fail: &'static str,
    steps: Arc<Mutex<Vec<&'static str>>>,
}

impl Probe {
    fn step(&self, step: &'static str) -> Result<(), Error> {
        self.steps
            .lock()
            .map_err(|_| Error::Driver("lock".into()))?
            .push(step);
        if step == self.fail {
            return Err(Error::Driver(step.into()));
        }
        Ok(())
    }

    fn access(&self, step: &'static str) -> Result<(), RegistryError> {
        self.step(step)
            .map_err(|e| RegistryError::new("test", step, e.to_string()))
    }
}

impl GuestAccess for Probe {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        assert_eq!(at, AT);
        self.access("read")?;
        bytes.copy_from_slice(&self.word.load(Ordering::Acquire).to_le_bytes());
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        self.access("fallback")
    }

    fn release_word(
        &self,
        at: u64,
    ) -> Result<Option<os::sections::ReleaseWord<'_>>, RegistryError> {
        assert_eq!(at, AT);
        self.access("prepare")?;
        Ok(Some(Box::new(move |word| {
            self.access("publish")?;
            self.word.store(word, Ordering::Release);
            Ok(())
        })))
    }
}

impl Completion for Probe {
    fn wait(&self, _: u64) -> Result<(), Error> {
        self.step("fence")
    }
}

impl DeviceWrites for Probe {
    fn release_submitted(&self) -> Result<Option<Done>, Error> {
        if self.steps.lock().unwrap().last() == Some(&"status") {
            self.step("recheck")?;
            return Ok(None);
        }
        self.step("submitted")?;
        let proof = Probe {
            steps: self.steps.clone(),
            fail: self.fail,
            ..Probe::default()
        };
        Ok(Some(Done::new(Arc::new(proof), 1)))
    }

    fn before_host(&self, at: u64, bytes: u64, write: bool) -> Result<(), Error> {
        assert_eq!((at, bytes, write), (AT, 4, true));
        self.step("hazard")
    }
}

struct Device<'a>(&'a Probe, Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>);

impl Renderer for Device<'_> {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        unreachable!()
    }
    fn reads_done(&mut self, _: &'static str) -> Result<(), Error> {
        self.0.step("reads")
    }
    fn dispatches_done(&mut self) -> Result<(), Error> {
        self.0.step("send")
    }
    fn guest_writing(&mut self, range: Option<(u64, u64)>) -> Result<(), Error> {
        assert_eq!(range, Some((AT, 4)));
        self.0.step("live")
    }
    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        assert_eq!(why, Flush::EndOfShader);
        if let Some((sent, resume)) = self.1.take() {
            sent.send(()).map_err(|e| Error::Driver(e.to_string()))?;
            resume
                .recv_timeout(Duration::from_secs(5))
                .map_err(|e| Error::Driver(e.to_string()))?;
        }
        self.0.step("status")
    }
    fn guest_wrote(&mut self, range: Option<(u64, u64)>) {
        assert_eq!(range, Some((AT, 4)));
        let _ = self.0.step("notified");
    }
}

const ORDER: [&str; 11] = [
    "reads",
    "prepare",
    "send",
    "submitted",
    "fence",
    "live",
    "status",
    "recheck",
    "hazard",
    "publish",
    "notified",
];

#[test]
fn every_failure_stops_before_visibility_without_replay() {
    for (index, fail) in ORDER[..ORDER.len() - 1].iter().enumerate() {
        let probe = Arc::new(Probe {
            fail,
            ..Probe::default()
        });
        let memory = Ordered::new(&*probe).waiting_for(Some(probe.clone()));
        let mut device = Device(&probe, None);
        let mut executor = Executor::new().unwrap();
        let error = executor
            .operation(RELEASE_MEMORY, false, &BODY, &memory, &mut device)
            .unwrap_err();
        assert!(error.to_string().contains(fail), "{error}");
        assert_eq!(probe.word.load(Ordering::Acquire), 0);
        assert_eq!(*probe.steps.lock().unwrap(), ORDER[..=index]);
        assert_eq!(memory.deferred_at(AT, 4), "empty");
    }
}

#[test]
fn poll_needs_no_followup_and_next_masked_wait_reads_the_actual_word() {
    let probe = Arc::new(Probe::default());
    let memory = Ordered::new(&*probe).waiting_for(Some(probe.clone()));
    let (sent, seen) = mpsc::channel();
    let (resume, held) = mpsc::channel();
    let mut device = Device(&probe, Some((sent, held)));
    let mut executor = Executor::new().unwrap();
    std::thread::scope(|scope| {
        let word = &probe.word;
        scope.spawn(move || {
            seen.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(word.load(Ordering::Acquire), 0);
            resume.send(()).unwrap();
            let start = std::time::Instant::now();
            while word.load(Ordering::Acquire) != 99 {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::yield_now();
            }
        });
        executor
            .operation(RELEASE_MEMORY, false, &BODY, &memory, &mut device)
            .unwrap();
    });
    assert_eq!(*probe.steps.lock().unwrap(), ORDER);
    let wait = [0x13, AT as u32, 0, 3, 0xf];
    executor
        .operation(WAIT_REGISTER_OR_MEMORY, false, &wait, &memory, &mut device)
        .unwrap();
    assert_eq!(probe.steps.lock().unwrap().last(), Some(&"read"));
    let mut next = BODY;
    next[4] = 100;
    executor
        .operation(RELEASE_MEMORY, false, &next, &memory, &mut device)
        .unwrap();
    assert_eq!(probe.word.load(Ordering::Acquire), 100);
    assert!(executor.take_events().is_empty());
}

struct Failed;
impl Completion for Failed {
    fn wait(&self, _: u64) -> Result<(), Error> {
        Err(Error::Driver("older label failed".into()))
    }
}

#[test]
fn ambiguous_forms_decline_and_even_an_unrelated_label_failure_blocks_publication() {
    let probe = Probe::default();
    let memory = Ordered::new(&probe);
    let mut device = Device(&probe, None);
    for (index, value) in [
        (0, 0),
        (1, 0x2301_0000),
        (1, 0x2200_0000),
        (1, 0x4300_0000),
        (2, 1),
        (3, 256),
        (5, 1),
    ] {
        let mut body = BODY;
        body[index] = value;
        assert!(!land(&body, &memory, &mut device).unwrap());
    }
    assert!(!land(&BODY[..5], &memory, &mut device).unwrap());
    memory
        .push(
            [0, AT as u32 + 4, 1 << 29, 42, 0],
            Some(Done::new(Arc::new(Failed), 1)),
        )
        .unwrap();
    assert!(probe.steps.lock().unwrap().is_empty());
    let error = Executor::new()
        .unwrap()
        .operation(RELEASE_MEMORY, false, &BODY, &memory, &mut device)
        .unwrap_err();
    assert!(error.to_string().contains("older label failed"));
    assert_eq!(
        *probe.steps.lock().unwrap(),
        ["reads", "prepare", "send", "live", "status"]
    );
    assert_eq!(probe.word.load(Ordering::Acquire), 0);
    assert_eq!(memory.deferred_at(AT + 4, 4), "overlap");
}
