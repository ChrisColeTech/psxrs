//! The write tracker's page protection on a real mapping of this process: armed pages fault
//! once and come back writable with the write kept; plain pages that aren't armed, and pages
//! that aren't plain, never fault into it; disarming and un-plaining leave pages writable.

use std::sync::Mutex;

use super::{Guard, runs};
use crate::constants::track::GUARD_PAGE_SHIFT;

/// One guard is active at a time: the tests that install one run one after another.
static ONE: Mutex<()> = Mutex::new(());

const PAGES: u64 = 64;

/// A private read-write mapping of `PAGES` tracker pages, and its guard.
fn guarded() -> (usize, &'static Guard) {
    let bytes = (PAGES as usize) << GUARD_PAGE_SHIFT;
    let protection = libc::PROT_READ | libc::PROT_WRITE;
    let flags = libc::MAP_PRIVATE | libc::MAP_ANON;
    // SAFETY: a fresh anonymous mapping, never unmapped (the guard outlives the test).
    let base = unsafe { libc::mmap(std::ptr::null_mut(), bytes, protection, flags, -1, 0) };
    assert_ne!(base, libc::MAP_FAILED);
    let base = base as usize;
    let guard = Guard::install(base, bytes as u64).expect("installed");
    (base, guard)
}

fn write(base: usize, page: u64, value: u64) {
    let at = base + ((page as usize) << GUARD_PAGE_SHIFT) + 8;
    // SAFETY: inside the test's mapping; an armed page faults into the guard, which makes it
    // writable, and the store runs again.
    unsafe { std::ptr::write_volatile(at as *mut u64, value) };
}

fn read(base: usize, page: u64) -> u64 {
    let at = base + ((page as usize) << GUARD_PAGE_SHIFT) + 8;
    // SAFETY: inside the test's mapping, which stays readable.
    unsafe { std::ptr::read_volatile(at as *const u64) }
}

#[test]
fn an_armed_page_faults_once_and_keeps_the_write() {
    let _one = ONE.lock().unwrap_or_else(|poison| poison.into_inner());
    let (base, guard) = guarded();
    guard.set_plain(0, PAGES, true);
    assert_eq!(guard.arm(0, 4), 4);
    assert!((0..4).all(|page| guard.armed(page)));
    let faults = guard.faults();
    write(base, 1, 0x1234);
    assert_eq!(read(base, 1), 0x1234);
    assert!(!guard.armed(1), "the write disarmed its page");
    assert!(
        guard.armed(0) && guard.armed(2) && guard.armed(3),
        "only its page"
    );
    assert_eq!(guard.faults(), faults + 1);
    write(base, 1, 0x5678);
    assert_eq!(
        guard.faults(),
        faults + 1,
        "a disarmed page writes without a fault"
    );
    assert_eq!(guard.arm(0, 4), 1, "only the disarmed page is armed again");
}

#[test]
fn only_plain_pages_are_armed_and_disarming_leaves_them_writable() {
    let _one = ONE.lock().unwrap_or_else(|poison| poison.into_inner());
    let (base, guard) = guarded();
    guard.set_plain(0, 8, true);
    assert_eq!(guard.arm(6, 4), 2, "pages 8 and 9 are not plain");
    assert!(guard.armed(6) && guard.armed(7) && !guard.armed(8));
    guard.disarm(6, 2);
    let faults = guard.faults();
    write(base, 6, 1);
    write(base, 8, 2);
    assert_eq!((read(base, 6), read(base, 8)), (1, 2));
    assert_eq!(guard.faults(), faults, "nothing was armed");
    assert_eq!(guard.arm(0, 2), 2);
    guard.set_plain(0, 2, false);
    assert!(!guard.armed(0) && !guard.plain(0), "un-plaining disarms");
    write(base, 0, 3);
    assert_eq!(read(base, 0), 3);
    assert_eq!(guard.faults(), faults);
    assert_eq!(guard.arm(0, 2), 0, "a page that isn't plain is never armed");
}

#[test]
fn another_thread_s_write_is_taken_too() {
    let _one = ONE.lock().unwrap_or_else(|poison| poison.into_inner());
    let (base, guard) = guarded();
    guard.set_plain(0, PAGES, true);
    assert_eq!(guard.arm(0, PAGES), PAGES);
    let writers: Vec<_> = (0..8u64)
        .map(|page| std::thread::spawn(move || write(base, page * 4, page + 100)))
        .collect();
    writers
        .into_iter()
        .for_each(|writer| writer.join().expect("joined"));
    for page in 0..8u64 {
        assert_eq!(read(base, page * 4), page + 100);
        assert!(!guard.armed(page * 4));
        assert!(guard.armed(page * 4 + 1));
    }
}

#[test]
fn runs_are_consecutive_wanted_pages() {
    let wanted = |page: u64| page != 3 && page != 4 && page != 8;
    assert_eq!(runs(0..10, wanted), vec![(0, 3), (5, 3), (9, 1)]);
    assert_eq!(runs(3..5, wanted), vec![]);
}
