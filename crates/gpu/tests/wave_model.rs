//! The wave model on the device (docs/waves/M7.md §12): the two shapes of side finding #11
//! (`shader`'s `support/wave_programs.rs`) run as one 64-lane wave in two subgroups of 32 over
//! guest memory imported by address, against what the console gives: the last active lane at
//! a shared address, and an uneven loop whose lanes read the other half's LDS in lockstep.
//! Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

use os::sections::{GuestSection, GuestSections};
use wave_programs::{LOOP_RESOURCES, SAME_ADDRESS, STORE_RESOURCES, UNEVEN_LOOP};

/// Where the buffer is in the guest, and the bytes of guest memory the test holds.
const GUEST: u64 = 0x1000_0000;
const BYTES: u64 = 2 << 20;
const PAGE: usize = 0x4000;
const POISON: u32 = 0xcccc_cccc;

/// Guest memory in this process: a page-aligned run of a large allocation (the system's own
/// pages, which the device imports as the runner's window is imported).
struct Memory {
    words: Vec<u32>,
    first: usize,
}

impl Memory {
    fn new() -> Self {
        let words = vec![POISON; (BYTES as usize + PAGE) / 4];
        let start = words.as_ptr() as usize;
        let first = (start.next_multiple_of(PAGE) - start) / 4;
        Self { words, first }
    }

    fn read(&self, count: usize) -> Vec<u32> {
        self.words[self.first..self.first + count].to_vec()
    }
}

impl GuestSections for Memory {
    fn generation(&self) -> u64 {
        0
    }

    fn live(&self) -> Vec<GuestSection> {
        vec![GuestSection {
            address: GUEST,
            size: BYTES,
            offset: 0,
            serial: 0,
        }]
    }

    fn open(&self, _section: &GuestSection) -> Result<u64, String> {
        Ok(self.words[self.first..].as_ptr() as u64)
    }
}

fn run(words: &[u32], resources: u32) -> Option<Memory> {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return None;
    }
    let memory = Memory::new();
    let binary = wave_programs::program(words, wave_programs::buffer(GUEST, 0x1000));
    gpu::execute_wave(&binary, resources, [1, 1, 1], &memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
    Some(memory)
}

#[test]
fn the_last_active_lane_wins_a_divergent_same_address_store() {
    let Some(memory) = run(&SAME_ADDRESS, STORE_RESOURCES) else {
        return;
    };
    let expected = wave_programs::same_address_expected();
    let found = memory.read(expected.len() + 1);
    assert_eq!(&found[..expected.len()], &expected[..]);
    // Lane 20 and up stored nothing past the run.
    assert_eq!(found[expected.len()], POISON);
}

#[test]
fn an_uneven_loop_reads_the_other_half_through_lds_in_lockstep() {
    let Some(memory) = run(&UNEVEN_LOOP, LOOP_RESOURCES) else {
        return;
    };
    let expected = wave_programs::uneven_loop_expected();
    assert_eq!(memory.read(64), expected);
}
