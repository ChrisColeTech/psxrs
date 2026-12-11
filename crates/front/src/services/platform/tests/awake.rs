//! The process asks macOS not to nap it (`adapter/appkit.m` `psxrs_stay_awake`): a game whose
//! window is covered or not in front still runs at its own priority
//! (docs/waves/FPS-FL.md step 13).

use std::ffi::c_int;

unsafe extern "C" {
    fn psxrs_stay_awake() -> c_int;
}

#[test]
fn the_process_holds_an_activity_that_keeps_it_out_of_app_nap() {
    // SAFETY: the adapter's function takes nothing and may be called from any thread.
    let first = unsafe { psxrs_stay_awake() };
    // SAFETY: as above; a second call finds the activity held.
    let again = unsafe { psxrs_stay_awake() };
    assert_eq!((first, again), (1, 1));
}
