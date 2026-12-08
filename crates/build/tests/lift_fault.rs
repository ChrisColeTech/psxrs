#![cfg(any(windows, target_os = "macos"))]
//! The real `psxrs-build lift-run` on a guest whose second thread calls a function that is not
//! implemented while main waits (`guests/waiting_main.rs`; on macOS `guests/macos/waiting_main.c`,
//! two threads of the one process). Neptunia x SK stood still like that, without a word.

#![allow(clippy::expect_used)]

mod lift_package;

#[test]
fn a_failed_import_on_another_thread_is_printed_and_ends_the_run() {
    // sceKernelCreateSema, sceKernelWaitSema and a function nothing implements
    let nids = ["188x57JYp0g", "Zxa0VhQVTsk", "zz-not-there"];
    let (status, text) = lift_package::run(&lift_package::package("waiting_main", &nids));
    assert_eq!(status.code(), Some(1), "{text}");

    let reason = "Unimplemented libkernel:zz-not-there:zz-not-there: no sourced implementation";
    let expected = format!(
        "lift import failed: library=libkernel function=zz-not-there nid=zz-not-there thread=2 \
         caller=0x140849e89 reason={reason}\n\
         psxrs-build: lift guest stopped at {reason}\n"
    );
    assert_eq!(text, expected, "main's released wait is not a fault");
}
