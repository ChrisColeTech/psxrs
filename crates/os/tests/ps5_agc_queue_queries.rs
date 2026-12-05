#![allow(clippy::expect_used)]

//! The PS5's submit calls and what a buffer's packets ask of the display. The queue here
//! records what it is given, then makes the test's display calls.

#[allow(dead_code)]
mod support;
#[allow(dead_code)]
mod video_out_fixture;

use std::sync::{Arc, Mutex};

use os::{AgcDisplay, AgcQueue, Backend, Call, CommandBuffer, GuestAccess, RegistryError, Value};
use support::{QueryArgs, vec_memory};
use video_out_fixture::{Fixture, fixture};

const DRIVER: &str = "libSceAgcDriver";
const SUBMIT: &str = "UglJIZjGssM";
const SUBMIT_AGR: &str = "AhGvpITrf4M";
const DESCRIPTION: u64 = 0x1300;

type Work = Box<dyn Fn(&dyn AgcDisplay) -> Result<(), RegistryError> + Send>;

#[derive(Default)]
struct Queue {
    buffers: Mutex<Vec<CommandBuffer>>,
    work: Mutex<Option<Work>>,
    frames: Mutex<u32>,
}

impl AgcQueue for Queue {
    fn submit(
        &self,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        _: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        self.buffers.lock().expect("buffers").push(buffer);
        match &*self.work.lock().expect("work") {
            Some(work) => work(display),
            None => Ok(()),
        }
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        *self.frames.lock().expect("frames") += 1;
        Ok(())
    }
}

struct Title {
    fixture: Fixture,
    queue: Arc<Queue>,
}

impl Title {
    /// An open port with two PS4 buffers, at slots 0 and 1.
    fn new() -> Self {
        let mut fixture = fixture();
        let queue = Arc::new(Queue::default());
        os::register_agc_submit(&mut fixture.registry, &fixture.video, queue.clone())
            .expect("submit");
        assert_eq!(fixture.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
        fixture.attribute(1280, 1280, 0);
        let buffers = vec![1, 0, 0x1200, 2, 0x1100];
        assert_eq!(fixture.video("w3BY+tAEiQY", buffers), 0);
        Self { fixture, queue }
    }

    fn call(&self, module: &str, nid: &str, argument: u64) -> Result<u64, RegistryError> {
        self.call_with(module, nid, vec![argument])
    }

    fn call_with(&self, module: &str, nid: &str, integers: Vec<u64>) -> Result<u64, RegistryError> {
        let args = QueryArgs {
            integers,
            memory: Arc::clone(&self.fixture.memory),
        };
        let call = Call {
            backend: Backend::Native,
            thread: 1,
            module,
            nid,
            caller: 0x4000,
            args: &args,
        };
        match self.fixture.registry.call(call)? {
            Value::Integer(value) => Ok(value),
            Value::Float(_) => unreachable!("integer result"),
        }
    }

    fn describe(&self, address: u64, words: u32) {
        let memory = &self.fixture.memory;
        vec_memory::write(memory, DESCRIPTION, &address.to_le_bytes()).expect("address");
        vec_memory::write(memory, DESCRIPTION + 8, &words.to_le_bytes()).expect("words");
    }

    /// Submits a buffer whose packets make these display calls.
    fn run(
        &self,
        work: impl Fn(&dyn AgcDisplay) -> Result<(), RegistryError> + Send + 'static,
    ) -> Result<u64, RegistryError> {
        *self.queue.work.lock().expect("work") = Some(Box::new(work));
        self.describe(0x1000, 4);
        self.call(DRIVER, SUBMIT, DESCRIPTION)
    }

    fn shown(&self) -> Vec<u64> {
        let shown = self.fixture.host.presented.lock().expect("shown");
        shown.iter().flatten().map(|it| it.address).collect()
    }
}

#[test]
fn a_submit_gives_its_buffer_to_the_gfx10_queue_only() {
    let title = Title::new();
    title.describe(0x8_8040_0540, 1416);
    assert_eq!(title.call(DRIVER, SUBMIT, DESCRIPTION), Ok(0));
    let buffers = title.queue.buffers.lock().expect("buffers").clone();
    let expected = CommandBuffer {
        address: 0x8_8040_0540,
        bytes: 1416 * 4,
    };
    assert_eq!(buffers, [expected]);
    let gfx7 = title.fixture.host.submitted.lock().expect("gfx7").len();
    assert_eq!(gfx7, 0, "the PS4's executor is not used");
    assert_eq!(title.call(DRIVER, SUBMIT, 0), Ok(0x8002_0016));
    for (address, words) in [(0, 4), (0x1002, 4), (0x1000, 0), (0x1000, 0x10_0000)] {
        title.describe(address, words);
        let error = title.call(DRIVER, SUBMIT, DESCRIPTION).expect_err("bad");
        assert!(error.detail.contains("words at"), "{error}");
    }
    let error = title.call(DRIVER, SUBMIT_AGR, DESCRIPTION);
    let error = error.expect_err("the asynchronous form");
    assert_eq!(error.kind, "Unimplemented");
    assert_eq!(title.queue.buffers.lock().expect("buffers").len(), 1);
}

/// A compute buffer reaches the queue's compute submit with its queue id; this queue has none,
/// so it refuses by name. An empty buffer runs nothing; a queue outside the compute range
/// and a missing description stop by name.
#[test]
fn a_compute_submit_names_its_queue() {
    const ACB: &str = "gSRnr79F8tQ";
    let title = Title::new();
    title.describe(0x8_0000_0100, 16);
    let error = title.call_with(DRIVER, ACB, vec![0x21, DESCRIPTION]);
    let error = error.expect_err("no compute queue");
    assert!(
        error
            .detail
            .contains("compute queue 0x21: 64 bytes at 0x800000100")
    );
    title.describe(0x8_0000_0100, 0);
    assert_eq!(title.call_with(DRIVER, ACB, vec![0x21, DESCRIPTION]), Ok(0));
    for (queue, description) in [(0x1f, DESCRIPTION), (0x59, DESCRIPTION), (0x20, 0)] {
        let error = title.call_with(DRIVER, ACB, vec![queue, description]);
        assert_eq!(error.expect_err("refused").kind, "Unimplemented");
    }
    assert!(title.queue.buffers.lock().expect("buffers").is_empty());
}

#[test]
fn a_queue_error_stops_the_submit_and_a_suspend_point_ends_the_frame() {
    let title = Title::new();
    let error = title.run(|_| Err(RegistryError::new("gpu", "test", "packet 5")));
    assert_eq!(error.expect_err("stopped").detail, "packet 5");
    assert_eq!(*title.queue.frames.lock().expect("frames"), 0);
    assert_eq!(title.call("libSceAgc", "h9z6+0hEydk", 0), Ok(0));
    assert_eq!(*title.queue.frames.lock().expect("frames"), 1);
}

/// A buffer is safe only after a vblank completes its flip. A flip waits for room: with two
/// buffers, the queue holds two flips, and the third waits for one to complete.
#[test]
fn a_safe_wait_and_a_full_queue_wait_for_a_vblank() {
    let title = Title::new();
    let pending = |title: &Title| title.fixture.video("zgXifHT9ErY", vec![1]);
    let one = title.run(|display| {
        display.wait_safe(1, 0)?;
        display.flip(1, 0, 1, 7)?;
        display.wait_safe(1, 0)
    });
    assert_eq!(one, Ok(0));
    assert_eq!(pending(&title), 0, "the wait saw the flip complete");
    let three = title.run(|display| {
        assert_eq!(display.buffers()?, [(0, 0x10_0000), (1, 0x20_0000)]);
        display.flip(1, 1, 1, 8)?;
        display.flip(1, 0, 1, 9)?;
        display.flip(1, 1, 1, 10)
    });
    assert_eq!(three, Ok(0));
    assert_eq!(title.shown(), [0x10_0000, 0x20_0000, 0x10_0000, 0x20_0000]);
}

#[test]
fn what_the_display_does_not_know_stops_by_name() {
    let title = Title::new();
    for (port, buffer, mode, named) in [
        (2, 0, 1, "buffer 0 of port 2"),
        (1, 2, 1, "buffer 2 of port 1"),
        (1, u32::MAX, 1, "buffer 4294967295"),
        (1, 0, 2, "flip mode 2"),
    ] {
        let error = title.run(move |display| display.flip(port, buffer, mode, 0));
        let error = error.expect_err(named);
        assert!(error.detail.contains(named), "{error}");
    }
    let error = title.run(|display| display.wait_safe(1, 5));
    let error = error.expect_err("not registered");
    assert!(error.detail.contains("buffer 5 of port 1"), "{error}");
    assert!(title.shown().is_empty());
}
