//! A hook through the import slots, with the test as the runner's thread: the registers go out
//! and come back, the answer is the hook's, a guest call in the middle runs on the hooking
//! thread's slot, and a call that halted is not taken for a result.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::{GuestAccess, RegistryError};

use super::super::context::Callbacks;
use super::{answer, call, registers};
use crate::cli::lift_run::frames_ahead::{Frames, Guest, Hook};
use crate::constants::slots as words;
use crate::lift::title_hooks::{FIRST_LIGHT, FRAMES_AHEAD};
use crate::services::platform::{GuestAnswer, SlotRequest, Slots};

const SLOT: usize = 3;
const LIMIT: Duration = Duration::from_secs(5);

/// A guest call as the slot workers make one: asked of the waiting thread, its result posted back.
struct Link(Arc<Slots>);

impl Callbacks for Link {
    fn function(&self, entry: u64, arguments: [u64; 4]) -> Result<u64, RegistryError> {
        self.0.call(SLOT, entry, arguments);
        let result = self.0.next_request(SLOT, Duration::ZERO);
        let result = result.ok_or_else(|| RegistryError::new("t", "t", "ended"))?;
        assert_eq!(result.index, words::RESULT);
        match result.integers[1] {
            0 => Ok(result.integers[0]),
            _ => Err(RegistryError::new("t", "t", "halted")),
        }
    }
}

fn slots(label: &str) -> Arc<Slots> {
    let name = format!("Local\\psxrs-hook-test-{}-{label}", std::process::id());
    Arc::new(Slots::create(&name).unwrap())
}

/// The post `lx_hook` makes for hook `id` with `gpr`.
fn post(id: u32, gpr: [u64; 16]) -> SlotRequest {
    SlotRequest {
        request: 1,
        thread: SLOT as u64,
        index: words::HOOK,
        integers: [u64::from(id), 0, 0, 0, 0, 0],
        xmm: std::array::from_fn(|i| u128::from(gpr[2 * i]) | (u128::from(gpr[2 * i + 1]) << 64)),
        thread_pointer: 0x7000,
        ..SlotRequest::default()
    }
}

/// The host's worker for one hook: the request, then `answer` with `hook`.
fn serve(slots: &Arc<Slots>, hook: Option<Hook>) -> std::thread::JoinHandle<()> {
    let slots = Arc::clone(slots);
    std::thread::spawn(move || {
        let request = slots.next_request(SLOT, Duration::ZERO).expect("a hook");
        let link: Arc<dyn Callbacks> = Arc::new(Link(Arc::clone(&slots)));
        answer(&slots, SLOT, &request, hook.as_ref(), &link);
    })
}

fn wait(slots: &Slots) -> GuestAnswer {
    slots.answer_as_guest(SLOT, LIMIT).expect("an answer")
}

fn numbered() -> [u64; 16] {
    std::array::from_fn(|index| 0x1000 + index as u64)
}

#[test]
fn the_registers_a_hook_post_carries_are_the_threads() {
    assert_eq!(registers(&post(9, numbered())), numbered());
}

#[test]
fn a_hook_changes_registers_calls_the_guest_and_answers() {
    let slots = slots("call");
    let hook: Hook = Arc::new(|id, gpr| {
        assert_eq!(id, 7);
        gpr[3] = gpr[12] + 1;
        gpr[0] = call(0x1234, [1, 2, 3, 4]).unwrap_or(0xdead);
        true
    });
    let host = serve(&slots, Some(hook));
    slots.post_as_guest(SLOT, &post(7, numbered()));
    // The hook's guest call comes to the waiting thread first.
    let asked = wait(&slots);
    assert_eq!((asked.kind, asked.value), (words::CALL, 0x1234));
    assert_eq!(asked.integers, [1, 2, 3, 4]);
    let result = SlotRequest {
        index: words::RESULT,
        thread: SLOT as u64,
        integers: [0x99, 0, 0, 0, 0, 0],
        ..SlotRequest::default()
    };
    slots.post_as_guest(SLOT, &result);
    let answered = wait(&slots);
    host.join().unwrap();
    assert_eq!((answered.kind, answered.value), (words::INTEGER, 1));
    let mut expected = numbered();
    (expected[0], expected[3]) = (0x99, 0x100d);
    assert_eq!(answered.vectors, expected);
}

#[test]
fn a_guest_call_that_halted_is_no_result() {
    let slots = slots("halted");
    let hook: Hook = Arc::new(|_, gpr| {
        gpr[0] = call(0x1234, [0; 4]).unwrap_or(0xdead);
        false
    });
    let host = serve(&slots, Some(hook));
    slots.post_as_guest(SLOT, &post(1, numbered()));
    assert_eq!(wait(&slots).kind, words::CALL);
    let halted = SlotRequest {
        index: words::RESULT,
        thread: SLOT as u64,
        integers: [0x99, 1, 0, 0, 0, 0],
        ..SlotRequest::default()
    };
    slots.post_as_guest(SLOT, &halted);
    let answered = wait(&slots);
    host.join().unwrap();
    assert_eq!((answered.kind, answered.value), (words::INTEGER, 0));
    assert_eq!(answered.vectors[0], 0xdead);
}

#[test]
fn without_a_hook_the_answer_is_zero_and_the_registers_stay() {
    let slots = slots("none");
    let host = serve(&slots, None);
    slots.post_as_guest(SLOT, &post(2, numbered()));
    let answered = wait(&slots);
    host.join().unwrap();
    assert_eq!((answered.kind, answered.value), (words::INTEGER, 0));
    assert_eq!(answered.vectors, numbered());
    assert_eq!(call(1, [0; 4]), None, "no guest call outside a hook");
}

#[derive(Default)]
struct Memory(Mutex<BTreeMap<u64, u8>>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.0.lock().unwrap();
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = memory.get(&(address + index as u64)).copied().unwrap_or(0);
        }
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.0.lock().unwrap();
        for (index, byte) in bytes.iter().enumerate() {
            memory.insert(address + index as u64, *byte);
        }
        Ok(())
    }
}

/// First Light's frame wait through the slot: rbx becomes the label of frame N-2 (submitted 9,
/// so 8), and the guest continues at the resume address (answer 1).
#[test]
fn first_lights_frame_wait_through_the_slot() {
    const BASE: u64 = 0x1_4000_0000;
    const CONTEXT: u64 = 0x10_0000;
    let memory = Arc::new(Memory::default());
    for site in FRAMES_AHEAD.sites {
        memory.write(BASE + site.offset, site.original).unwrap();
    }
    memory.write(CONTEXT + 0x130, &9u64.to_le_bytes()).unwrap();
    let guest = Guest {
        memory: memory.clone(),
        call: Box::new(call),
        settle: Box::new(|| Ok(())),
        stopped: Box::new(|| false),
    };
    let frames = Arc::new(Frames::new(guest, BASE, &FIRST_LIGHT));
    let hook: Hook = Arc::new(move |id, gpr| frames.hook(id, gpr));
    let slots = slots("frames");
    let host = serve(&slots, Some(hook));
    let mut gpr = numbered();
    (gpr[12], gpr[13]) = (CONTEXT, 0x20_0000);
    slots.post_as_guest(SLOT, &post(0, gpr));
    let answered = wait(&slots);
    host.join().unwrap();
    assert_eq!((answered.kind, answered.value), (words::INTEGER, 1));
    gpr[3] = 8;
    assert_eq!(answered.vectors, gpr);
}

#[test]
fn close_interrupts_a_pending_particle_join_without_completing_its_label() {
    const BASE: u64 = 0x1_4000_0000;
    let slots = slots("join");
    let memory = Arc::new(Memory::default());
    for site in FRAMES_AHEAD.sites {
        memory.write(BASE + site.offset, site.original).unwrap();
    }
    let mut gpr = numbered();
    gpr[3] = BASE + FIRST_LIGHT.particle_manager;
    let label = 0x40_0000u64;
    memory
        .write(BASE + FIRST_LIGHT.labels, &label.to_le_bytes())
        .unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let poll = Arc::clone(&slots);
    memory.write(gpr[3] + 0x1b88, &5u32.to_le_bytes()).unwrap();
    let guest = Guest {
        memory: memory.clone(),
        call: Box::new(call),
        settle: Box::new(|| Ok(())),
        stopped: Box::new(move || {
            let _ = tx.try_send(());
            poll.hooks_stopped()
        }),
    };
    let frames = Frames::new(guest, BASE, &FIRST_LIGHT);
    assert!(frames.hook(4, &mut gpr));
    let hook: Hook = Arc::new(move |id, gpr| frames.hook(id, gpr));
    let host = serve(&slots, Some(hook));
    slots.post_as_guest(SLOT, &post(4, gpr));
    rx.recv_timeout(LIMIT).expect("entered label wait");
    assert!(slots.answer_as_guest(SLOT, Duration::ZERO).is_none());
    slots.cancel_main();
    let answer = slots.answer_as_guest(SLOT, Duration::from_secs(1));
    let mut value = [0; 4];
    memory.read(label, &mut value).unwrap();
    memory.write(label, &5u32.to_le_bytes()).unwrap();
    host.join().unwrap();
    assert_eq!(value, [0; 4]);
    let answer = answer.expect("cancelled before label completion");
    assert_eq!(answer.kind, words::ERROR);
}
