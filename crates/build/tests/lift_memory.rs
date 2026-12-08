#![cfg(windows)]
//! The real `psxrs-build lift-run` on a guest that answers no request for its memory
//! (`guests/own_memory.rs`): an import's arguments are read and written without one, and a bad
//! pointer ends the run by name, with the guest alive to be told (it used to fault in the guest).

#![allow(clippy::expect_used)]

mod lift_package;

#[test]
fn an_import_reads_and_writes_guest_memory_without_a_request() {
    // sceKernelCreateSema, scePthreadMutexUnlock
    let nids = ["188x57JYp0g", "tn3VlD0hG60"];
    let (status, text) = lift_package::run(&lift_package::package("own_memory", &nids));
    assert_eq!(status.code(), Some(1), "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert_eq!(
        lines[0],
        "create: [\"RETURN\", \"I\", \"0\"], handle written: true"
    );
    assert_eq!(
        lines[1],
        "unlock a destroyed mutex: [\"RETURN\", \"I\", \"80020016\"]"
    );
    let failed = "lift import failed: library=libkernel function=scePthreadMutexUnlock \
                  nid=tn3VlD0hG60 thread=1 caller=0x140849e89 reason=guest memory read: 0x";
    assert!(lines[2].starts_with(failed), "{text}");
    let stopped = "psxrs-build: lift guest stopped at guest memory read: 0x";
    assert!(lines[3].starts_with(stopped), "{text}");
}
