use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use os::{GuestAccess, RegistryError};

use super::{FIRST_LIGHT, FRAMES_AHEAD, Frames, Guest, R12, R13, RBX};

const BASE: u64 = 0x1_4000_0000;
const CONTEXT: u64 = 0x10_0000;
const SIZE: u32 = 0x100;
/// Where the fake pool allocator hands out third slots.
const THIRD: u64 = 0x90_0000;
const WAIT: u32 = 0;
const ROTATE: u32 = 1;
const FREE: u32 = 2;
const JOIN: u32 = 4;

#[derive(Default)]
struct Memory(Mutex<BTreeMap<u64, u8>>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self
            .0
            .lock()
            .map_err(|_| RegistryError::new("t", "t", "poisoned"))?;
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = memory.get(&(address + index as u64)).copied().unwrap_or(0);
        }
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self
            .0
            .lock()
            .map_err(|_| RegistryError::new("t", "t", "poisoned"))?;
        for (index, byte) in bytes.iter().enumerate() {
            memory.insert(address + index as u64, *byte);
        }
        Ok(())
    }
}

impl Memory {
    fn put(&self, address: u64, value: u64) {
        self.write(address, &value.to_le_bytes()).unwrap();
    }

    fn word(&self, address: u64) -> u64 {
        let mut bytes = [0; 8];
        self.read(address, &mut bytes).unwrap();
        u64::from_le_bytes(bytes)
    }
}

/// First Light's code at its sites, a graphics context whose five rings have slots at
/// 0x20_0000 + ring * 0x1000 (first) and + 0x800 (second), and an allocator that answers
/// `THIRD + ring * 0x1000` (or nothing, `allocates` false).
fn frames(allocates: bool) -> (Arc<Memory>, Frames) {
    let memory = Arc::new(Memory::default());
    for site in FRAMES_AHEAD.sites {
        memory.write(BASE + site.offset, site.original).unwrap();
    }
    for (ring, offset) in [0x28u64, 0x58, 0x88, 0xb8, 0xe8].iter().enumerate() {
        let first = 0x20_0000 + ring as u64 * 0x1000;
        memory.put(CONTEXT + offset, first);
        memory.put(CONTEXT + offset + 8, first + 0x800);
        memory
            .write(CONTEXT + offset + 0x20, &SIZE.to_le_bytes())
            .unwrap();
        memory
            .write(CONTEXT + offset + 0x28, &0u32.to_le_bytes())
            .unwrap();
    }
    memory.put(CONTEXT + 0x130, 9);
    memory.put(BASE + FIRST_LIGHT.rotate_rax, 0x5eed);
    let handed = Mutex::new(0u64);
    let call = move |entry: u64, arguments: [u64; 4]| {
        if entry != BASE + FIRST_LIGHT.allocate || !allocates {
            return Some(0);
        }
        assert_eq!((arguments[1], arguments[2]), (u64::from(SIZE), 0x400));
        let mut handed = handed.lock().unwrap();
        *handed += 1;
        Some(THIRD + (*handed - 1) * 0x1000)
    };
    let guest = Guest {
        memory: Arc::clone(&memory) as Arc<dyn GuestAccess>,
        call: Box::new(call),
        settle: Box::new(|| Ok(())),
        stopped: Box::new(|| false),
    };
    (memory, Frames::new(guest, BASE, &FIRST_LIGHT))
}

fn registers() -> [u64; 16] {
    let mut gpr = [0; 16];
    gpr[R12] = CONTEXT;
    gpr[R13] = 0x30_0000;
    gpr
}

#[test]
fn the_frame_submit_waits_for_frame_n_minus_2_s_label() {
    let (_, frames) = frames(true);
    let mut gpr = registers();
    assert!(frames.hook(WAIT, &mut gpr));
    assert_eq!(gpr[RBX], 8);
}

#[test]
fn without_third_slots_the_wait_stays_frame_n_minus_1_s() {
    let (_, frames) = frames(false);
    let mut gpr = registers();
    assert!(frames.hook(ROTATE, &mut gpr));
    assert!(frames.hook(WAIT, &mut gpr));
    assert_eq!(gpr[RBX], 9);
}

#[test]
fn each_ring_turns_over_three_buffers_its_own_two_and_the_third() {
    let (memory, frames) = frames(true);
    let ring = CONTEXT + 0x28;
    let mut current = Vec::new();
    for _ in 0..4 {
        let mut gpr = registers();
        assert!(frames.hook(ROTATE, &mut gpr));
        current.push(memory.word(ring + 0x10));
        assert_eq!(
            memory.word(ring + 0x18),
            memory.word(ring + 0x10) + u64::from(SIZE)
        );
        assert_eq!(gpr[0], 0x5eed);
        assert_eq!(gpr[1], memory.word(CONTEXT + 0xe8 + 0x18));
    }
    assert_eq!(current, [0x20_0800, THIRD, 0x20_0000, 0x20_0800]);
    let last_ring = CONTEXT + 0xe8;
    assert_eq!(memory.word(last_ring + 0x10), 0x20_4800);
}

#[test]
fn without_third_slots_each_ring_keeps_its_two() {
    let (memory, frames) = frames(false);
    let mut current = Vec::new();
    for _ in 0..3 {
        assert!(frames.hook(ROTATE, &mut registers()));
        current.push(memory.word(CONTEXT + 0x28 + 0x10));
    }
    assert_eq!(current, [0x20_0800, 0x20_0000, 0x20_0800]);
}

#[test]
fn a_slot_s_frees_are_held_back_one_frame() {
    let (memory, frames) = frames(true);
    assert!(frames.hook(ROTATE, &mut registers()));
    let list = 0x30_0000;
    let gpr = registers();
    // Slot 0: the record freed now is the other slot's (list + 0x10 + 24).
    memory.put(list + 8, 0);
    memory.put(list + 0x10 + 24, 0xaaaa);
    assert!(!frames.hook(FREE, &mut gpr.clone()));
    assert_eq!(
        memory.word(list + 0x10 + 24),
        0,
        "nothing held yet: an empty record"
    );
    memory.put(list + 8, 1);
    memory.put(list + 0x10, 0xbbbb);
    assert!(!frames.hook(FREE, &mut gpr.clone()));
    assert_eq!(memory.word(list + 0x10), 0xaaaa, "the record held a frame");
}

#[test]
fn the_particle_manager_s_join_waits_for_the_previous_frame_s_target() {
    let (memory, frames) = frames(true);
    let manager = BASE + FIRST_LIGHT.particle_manager;
    let holder = 0x40_0000;
    memory.put(BASE + FIRST_LIGHT.labels, holder);
    memory.write(manager + 0x1b8c, &2u32.to_le_bytes()).unwrap();
    memory.write(manager + 0x1b88, &5u32.to_le_bytes()).unwrap();
    memory.put(holder + 16, 0);
    let mut gpr = registers();
    gpr[RBX] = manager;
    // The first frame's previous target is 0: no wait though the label is behind.
    assert!(frames.hook(JOIN, &mut gpr));
    memory.put(holder + 16, 5);
    memory.write(manager + 0x1b88, &6u32.to_le_bytes()).unwrap();
    assert!(
        frames.hook(JOIN, &mut gpr),
        "the label reached the previous target"
    );
    gpr[RBX] = manager + 8;
    assert!(
        !frames.hook(JOIN, &mut gpr),
        "another object waits as the game"
    );
}

#[test]
fn code_that_is_not_the_table_s_gets_no_hook() {
    let (memory, frames) = frames(true);
    let site = &FRAMES_AHEAD.sites[0];
    memory.write(BASE + site.offset, &[0x90]).unwrap();
    let mut gpr = registers();
    assert!(!frames.hook(WAIT, &mut gpr));
    assert_eq!(gpr[RBX], 0);
}

#[test]
fn another_title_installs_no_hooks() {
    let (memory, _) = frames(true);
    let guest = Guest {
        memory,
        call: Box::new(|_, _| None),
        settle: Box::new(|| Ok(())),
        stopped: Box::new(|| false),
    };
    assert!(super::install("CUSA00223", BASE, guest).is_none());
}
