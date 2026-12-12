//! A scratch copy must not overwrite a simultaneous direct alias's stored bytes.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
#[path = "support/wave_memory.rs"]
mod wave_memory;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

use os::sections::{GuestSection, GuestSections};
use os::{GuestAccess, RegistryError};
use wave_memory::{GUEST, Memory, POISON, enabled};

const HALF: u64 = 1 << 20;

/// Same owned memory, presented as two imports so a crossing V# requires a scratch copy:
/// two views of the one section, the second from its middle.
struct Split(Memory);

/// Where a half's view starts in what `open` answers: on Windows that is the section's
/// handle, so the view names its offset in the section; elsewhere it is the memory's pointer,
/// which `open` moves to the half instead.
#[cfg(windows)]
fn placed(index: u64) -> (u64, u64) {
    (index * HALF, 0)
}

#[cfg(not(windows))]
fn placed(index: u64) -> (u64, u64) {
    (0, index * HALF)
}

impl GuestSections for Split {
    fn generation(&self) -> u64 {
        0
    }

    fn live(&self) -> Vec<GuestSection> {
        (0..2)
            .map(|index| GuestSection {
                address: GUEST + index * HALF,
                size: HALF,
                offset: placed(index).0,
                serial: index,
            })
            .collect()
    }

    fn open(&self, section: &GuestSection) -> Result<u64, String> {
        let moved = placed((section.address - GUEST) / HALF).1;
        self.0.open(section).map(|opened| opened + moved)
    }
}

impl GuestAccess for Split {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        GuestAccess::read(&self.0, address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        GuestAccess::write(&self.0, address, bytes)
    }

    fn sections(&self) -> Option<&dyn GuestSections> {
        Some(self)
    }
}

/// One invocation writes 11 through the crossing V#, then 22 through its shorter direct alias.
const STORES: [u32; 9] = [
    0x7e00_0280, // v_mov_b32 v0, 0
    0x7e02_028b, // v_mov_b32 v1, 11
    0xe070_1000,
    0x8000_0100, // buffer_store_dword v1, v0, s[0:3], 0 offen
    0x7e00_0284, // v_mov_b32 v0, 4
    0x7e02_0296, // v_mov_b32 v1, 22
    0xe070_1000,
    0x8001_0100, // buffer_store_dword v1, v0, s[4:7], 0 offen
    0xbf81_0000,
];

fn alias_case(second_bytes: u32) {
    if !enabled() {
        return;
    }
    let at = GUEST + HALF - 16;
    let mut user = wave_programs::buffer(at, 32);
    user.extend(wave_programs::buffer(at, second_bytes));
    let binary = lane_programs::binary(&STORES, user, lane_programs::RESOURCES, [1, 1, 1]);
    let memory = Split(Memory::new());
    // The default renderer falls through to the wave model on this named lane binding refusal.
    let refused = match gpu::execute_lane(&binary, [1; 3], &memory) {
        Ok(_) => false,
        Err(error) => {
            assert!(error.to_string().contains("copied buffer alias"), "{error}");
            assert_eq!(
                memory.0.read_at(at, 8),
                [POISON; 8],
                "refusal records no stores"
            );
            gpu::execute_wave(&binary, lane_programs::RESOURCES, [1; 3], &memory)
                .expect("wave fallback");
            true
        }
    };
    assert_eq!(memory.0.read_at(at, 4), [11, 22, POISON, POISON]);
    // The same range twice (32 bytes) shares one scratch slot, so both bindings are one backing
    // and the lane path runs it (FLWIN-SPEED item 5); an overlap that is not the same range
    // would have two backings and is refused.
    let same = second_bytes == 32;
    assert!(
        refused != same,
        "the separate scratch/direct backing must not execute silently"
    );
}

#[test]
fn a_copied_writable_alias_never_loses_the_direct_alias_write() {
    alias_case(16);
}

#[test]
fn two_copied_writable_bindings_of_one_range_share_a_slot_and_keep_both_writes() {
    alias_case(32);
}
