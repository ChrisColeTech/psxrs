//! How a guest thread meets the end of the run (G43). A macro, so that its text can be part of
//! the one transport constant; it comes first, before every call to the host.

macro_rules! ending {
    () => {
        r#"/* G43: once the run is ending (a failed or stopped call to the host, or main past its end), a
   guest thread other than main runs no further: not its exit hook, its destructors, its slot's
   retirement or the C runtime's thread exit, which raced stop_threads()'s TerminateThread when
   the host's stop woke a thread from a wait. It parks here holding nothing, and stop_threads()
   ends it there. Main unwinds as before, to say DONE. */
static void lx_park(void){for(;;)SleepEx(INFINITE,FALSE);}
static void lx_ending(Cpu*c){InterlockedExchange(&lifecycle_fault,1);c->halted=1;if(current_thread_id()!=1)lx_park();}
"#
    };
}
