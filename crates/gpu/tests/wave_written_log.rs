//! The wave model's written-page log (docs/waves/M7.md §28): a dispatch that stores to guest
//! memory tells the write watch the 16 KiB page it wrote (`os::watch::device_wrote`), and a
//! page it only read is not told. Its own test binary: the watch's device side is one per
//! process. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use std::sync::{Arc, Mutex};

use wave_memory::{GUEST, Memory, enabled};
use wave_programs::{SAME_ADDRESS, STORE_RESOURCES};

struct Told(Arc<Mutex<Vec<(u64, u64)>>>);

impl os::watch::DeviceMemory for Told {
    fn wrote(&self, ranges: &[(u64, u64)]) {
        self.0.lock().expect("told").extend_from_slice(ranges);
    }

    fn importing(&self, _: usize, _: u64, import: &mut dyn FnMut()) {
        import();
    }
}

#[test]
fn a_dispatch_s_stores_are_told_by_page() {
    if !enabled() {
        return;
    }
    let told = Arc::new(Mutex::new(Vec::new()));
    assert!(os::watch::register_device_memory(Box::new(Told(
        Arc::clone(&told)
    ))));
    let memory = Memory::new();
    let binary = wave_programs::program(&SAME_ADDRESS, wave_programs::buffer(GUEST, 0x1000));
    gpu::execute_wave(&binary, STORE_RESOURCES, [1, 1, 1], &memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
    let told = told.lock().expect("told").clone();
    let page = 1u64 << shader::wave_layout::PAGE_SHIFT;
    assert_eq!(
        told,
        vec![(GUEST & !(page - 1), page)],
        "one page, logged once"
    );
}
