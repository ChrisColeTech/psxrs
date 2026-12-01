use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
    VirtualAlloc, VirtualFree, VirtualProtect,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::ProcessMemory;

const PAGE: usize = 0x1000;

/// Memory that is not committed, or does not allow the access, is an error: never a fault, and
/// nothing is written to it. (Over the pipe, the runner touched it itself and the guest died.)
#[test]
fn memory_that_refuses_the_access_is_an_error() {
    // SAFETY: plain reservation of four pages at an address the system picks; checked below.
    let base = unsafe { VirtualAlloc(std::ptr::null(), 4 * PAGE, MEM_RESERVE, PAGE_NOACCESS) };
    assert!(!base.is_null());
    // SAFETY: the first three pages of the reservation made above.
    let committed = unsafe { VirtualAlloc(base, 3 * PAGE, MEM_COMMIT, PAGE_READWRITE) };
    assert!(!committed.is_null());
    let at = |page: usize| (base as usize + page * PAGE) as u64;
    // SAFETY: the pseudo-handle is always live.
    let memory = ProcessMemory::duplicate(unsafe { GetCurrentProcess() }).expect("handle");
    let mut read = [0; 8];

    memory.write(at(0), &[7; 8]).expect("write");
    memory.write(at(1), &[8; 8]).expect("write");
    memory.read(at(0), &mut read).expect("read");
    assert_eq!(read, [7; 8]);

    let mut old = 0;
    for (page, protection) in [(1, PAGE_READONLY), (2, PAGE_NOACCESS)] {
        // SAFETY: one committed page of this test's own reservation.
        let ok = unsafe { VirtualProtect(at(page) as *const _, PAGE, protection, &mut old) };
        assert_ne!(ok, 0);
    }
    memory
        .read(at(1), &mut read)
        .expect("a read-only page can be read");
    assert!(memory.write(at(1), &[9; 8]).is_err(), "read-only");
    memory.read(at(1), &mut read).expect("read");
    assert_eq!(read, [8; 8], "the refused write changed nothing");
    assert!(memory.read(at(2), &mut read).is_err(), "no access");
    assert!(memory.write(at(2), &[9; 8]).is_err(), "no access");
    assert!(memory.read(at(3), &mut read).is_err(), "not committed");
    assert!(memory.write(at(3), &[9; 8]).is_err(), "not committed");
    // into memory that refuses, from memory that does not
    assert!(memory.read(at(2) - 4, &mut read).is_err());

    // SAFETY: the reservation made above, released whole; nothing points into it any more.
    unsafe { VirtualFree(base, 0, MEM_RELEASE) };
}
