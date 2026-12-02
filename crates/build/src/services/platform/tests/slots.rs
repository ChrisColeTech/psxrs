use super::*;
use std::sync::{Arc, mpsc};
use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
use windows_sys::Win32::System::Memory::{OpenFileMappingW, FILE_MAP_ALL_ACCESS};

fn slots(label: &str) -> Arc<Slots> {
    Arc::new(Slots::create(&format!("Local\\slot-test-{}-{label}", std::process::id())).unwrap())
}

fn handles() -> u32 {
    let mut count = 0;
    // SAFETY: the pseudo-handle is live; count is writable.
    assert_ne!(unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) }, 0);
    count
}

#[test]
fn slot_waits_retirement_stop_and_mapping_cleanup() {
    // One test owns its measurements; run this filter alone for the handle/idle observations.
    let baseline = handles();
    let slots = slots("lifecycle");
    let held = handles();
    slots.slot_word(1, 12).store(words::IN_USE, Ordering::SeqCst);
    let (send, recv) = mpsc::channel();
    let peer = Arc::clone(&slots);
    let worker = std::thread::spawn(move || {
        assert_eq!(peer.next_request(1, Duration::ZERO), None);
        send.send(()).unwrap();
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while slots.slot_word(1, 4).load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert_eq!(slots.slot_word(1, 4).load(Ordering::SeqCst), 1, "host sleeps");
    let cpu = crate::services::platform::family_cpu();
    std::thread::sleep(Duration::from_millis(100));
    eprintln!("idle slot, 100 ms wall: family CPU {:?}",
        crate::services::platform::family_cpu().saturating_sub(cpu));
    slots.slot_word(1, 12).store(words::RETIRED, Ordering::SeqCst);
    // SAFETY: live request event, as a retiring guest signals it.
    unsafe { SetEvent(slots.requests[1]) };
    recv.recv_timeout(Duration::from_secs(2)).unwrap();
    worker.join().unwrap();
    slots.stop();
    // Stop wakes both peers, including a guest already asleep with a call in flight.
    for event in [slots.answers[2], slots.requests[2], slots.door] {
        // SAFETY: live event; bounded wait.
        assert_eq!(unsafe { WaitForSingleObject(event, 100) }, WAIT_OBJECT_0);
    }
    assert_eq!(slots.next_request(2, Duration::ZERO), None);
    assert_eq!(Arc::strong_count(&slots), 1);
    drop(slots);
    let name: Vec<u16> = format!("Local\\slot-test-{}-lifecycle", std::process::id())
        .encode_utf16().chain([0]).collect();
    // SAFETY: terminated name; a released mapping has no handles and can no longer be opened.
    let reopened = unsafe { OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, name.as_ptr()) };
    assert!(reopened.is_null(), "mapping survived its final owner");
    eprintln!("slot handles: baseline {baseline}, mapped {held}, released {}", handles());
}

#[test]
fn slot_publication_preserves_every_field_and_never_loses_a_wake() {
    let slots = slots("publication");
    let (send, recv) = mpsc::channel();
    let host = Arc::clone(&slots);
    let worker = std::thread::spawn(move || {
        for id in 1..=2000 {
            let Some(call) = host.next_request(1, Duration::from_micros(words::SPIN_MICROS)) else {
                return;
            };
            assert_eq!((call.request, call.thread, call.index, call.caller), (id, 1, 7, 0x1234));
            assert_eq!(call.integers, [id; 6]);
            assert_eq!(call.xmm, [u128::from(id) | (u128::from(!id) << 64); 8]);
            assert_eq!(call.stack, [!id; 4]);
            assert_eq!(call.thread_pointer, 0x5678);
            host.answer(1, words::INTEGER, id ^ 0xfeed);
        }
        send.send(()).unwrap();
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    for id in 1..=2000 {
        for (at, value) in [(16, 7), (24, id), (32, 1), (40, 0x1234), (256, 0x5678)] {
            slots.write(1, at, value);
        }
        for i in 0..6 { slots.write(1, 48 + 8 * i, id); }
        for i in 0..8 {
            slots.write(1, 96 + 16 * i, id);
            slots.write(1, 104 + 16 * i, !id);
        }
        for i in 0..4 { slots.write(1, 224 + 8 * i, !id); }
        slots.slot_word(1, 0).store(words::REQUEST, Ordering::SeqCst);
        if slots.slot_word(1, 4).load(Ordering::SeqCst) != 0 {
            // SAFETY: live event; the host advertised its wait.
            unsafe { SetEvent(slots.requests[1]) };
        }
        while slots.slot_word(1, 0).load(Ordering::Acquire) != words::ANSWER {
            if Instant::now() >= deadline { slots.stop(); panic!("lost wake at request {id}"); }
            std::thread::yield_now();
        }
        assert_eq!(slots.read(1, 264), id ^ 0xfeed);
        slots.slot_word(1, 0).store(words::IDLE, Ordering::SeqCst);
        if id % 100 == 0 { std::thread::sleep(Duration::from_millis(1)); }
    }
    recv.recv_timeout(Duration::from_secs(2)).unwrap();
    worker.join().unwrap();
}
