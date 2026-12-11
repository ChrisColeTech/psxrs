//! The real `psxrs-build lift-run` on a guest that makes a page read-only with
//! `sceKernelMprotect` (`guests/protected_memory.rs`; on macOS `guests/macos/protected_memory.c`,
//! whose `lx_guest_protect` really `mprotect`s the page): the host's next write to that page ends
//! the run by name, and the page before it can still be written. (How the real runner protects
//! a page, and what a guest's own write to it does, is `lift::runner`'s opt-in test.)

#![cfg(any(windows, target_os = "macos"))]
#![allow(clippy::expect_used)]

mod lift_package;

// sceKernelCreateSema, sceKernelMprotect
const NIDS: [&str; 2] = ["188x57JYp0g", "vSMAm3cxYTY"];
const FAILED: &str = "lift import failed: library=libkernel function=188x57JYp0g \
                      nid=188x57JYp0g thread=1 caller=0x140849e89 \
                      reason=guest memory write: 0x14000+0x8: ";
const STOPPED: &str = "psxrs-build: lift guest stopped at guest memory write: 0x14000+0x8: ";

#[test]
fn a_host_write_to_a_page_the_guest_protected_ends_the_run_by_name() {
    let (status, text) = lift_package::run(&lift_package::package("protected_memory", &NIDS));
    assert_eq!(status.code(), Some(1), "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 5, "{text}");
    // one whole 16 KiB page, readable
    assert_eq!(lines[0], "asked to protect 14000 4000 1");
    #[cfg(windows)]
    {
        assert_eq!(lines[1], "protect: [\"RETURN\", \"I\", \"0\"]");
        assert_eq!(
            lines[2],
            "create: [\"RETURN\", \"I\", \"0\"], handle written: true"
        );
    }
    #[cfg(target_os = "macos")]
    {
        assert_eq!(lines[1], "protect: 0");
        assert_eq!(lines[2], "create: 0, handle written: true");
    }
    assert!(lines[3].starts_with(FAILED), "{text}");
    assert!(lines[4].starts_with(STOPPED), "{text}");
}
