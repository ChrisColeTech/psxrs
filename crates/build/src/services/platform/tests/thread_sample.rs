use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, TLS_OUT_OF_INDEXES, TlsAlloc, TlsFree, TlsSetValue,
};

use super::*;
use crate::constants::sample as words;
use crate::services::platform::ProcessMemory;

/// A thread of this process is listed with its TEB, and the TLS value it set is in the TEB's
/// slots where `constants::sample` says (the sampler finds guest threads this way).
#[test]
fn a_threads_tls_value_is_read_from_its_teb() {
    // SAFETY: plain call; the index is checked and freed below.
    let slot = unsafe { TlsAlloc() };
    assert_ne!(slot, TLS_OUT_OF_INDEXES);
    let value = 0x1234_5670usize;
    let (stop, os_id) = (AtomicBool::new(false), AtomicU32::new(0));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            // SAFETY: the slot is allocated; the value is never dereferenced.
            assert_ne!(unsafe { TlsSetValue(slot, value as *const _) }, 0);
            os_id.store(current_thread_id(), Ordering::Release);
            while !stop.load(Ordering::Acquire) {
                std::thread::yield_now();
            }
        });
        while os_id.load(Ordering::Acquire) == 0 {
            std::thread::yield_now();
        }
        // SAFETY: plain call without arguments.
        let pid = unsafe { GetCurrentProcessId() };
        let threads = threads_of(pid).expect("threads");
        let id = os_id.load(Ordering::Acquire);
        let thread = threads
            .iter()
            .find(|thread| thread.id == id)
            .expect("listed");
        let memory = ProcessMemory::this_process().expect("own process");
        let mut bytes = [0u8; 8];
        let at = thread.teb + words::TEB_TLS_SLOTS + u64::from(slot) * 8;
        memory.read(at, &mut bytes).expect("TEB");
        assert_eq!(u64::from_le_bytes(bytes), value as u64);
        let rip = SampledThread::open(id).expect("open").rip().expect("rip");
        assert_ne!(rip, 0);
        stop.store(true, Ordering::Release);
    });
    // SAFETY: freed once, after the thread that used it has ended.
    unsafe { TlsFree(slot) };
}
