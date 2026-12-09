use super::super::*;
use super::manifest;

/// A host fault names the faulting host instruction apart from the address it touched, and says
/// whether that address lies inside the guest reservation (session 4: `address=` was the
/// instruction and was read as an escaped write; the target was guest address 0).
#[test]
fn host_faults_name_the_instruction_and_the_target() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    assert!(source.contains("instruction=%p access=%llu target=%llx %s=%llx"));
    assert!(source.contains("guest<LX_GUEST_BOUND?\"guest\":\"outside-guest\""));
}

/// A host fault says where the guest was: the registers, the top of the guest stack and the
/// return addresses on it, read without faulting again. The report leaves in one write, after
/// the handler is defined and before the transport installs it (W-X6: the old line was printed
/// in pieces, landed inside `lift-run`'s trace lines, and named no caller).
#[test]
fn host_faults_report_the_guest_callers_in_one_write() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    let handler = source.find("report_exception(EXCEPTION_POINTERS*info){");
    let installed = source.find("AddVectoredExceptionHandler(0,report_exception)");
    assert!(handler.expect("handler") < installed.expect("installation"));
    assert!(source.contains("lift fault registers"));
    assert!(source.contains("lift fault stack rsp=%llx words="));
    assert!(source.contains("lift fault returns (rsp offset:address)"));
    assert!(source.contains("if(fault_after_call(word))"));
    assert!(source.contains("ReadProcessMemory(GetCurrentProcess(),guest_base+a,out,n,&got)"));
    let body = &source[handler.expect("handler")..installed.expect("installation")];
    let body = &body[..body.find("EXCEPTION_CONTINUE_SEARCH").expect("handler end")];
    assert_eq!(body.matches("WriteFile(").count(), 1);
    assert!(!body.contains("fprintf("));
}

/// A guest thread other than main that halts by itself says where, with its registers and the
/// return addresses on its stack, in one write (Neptunia x SK's start-up job halted in libc's
/// `__dynamic_cast` and nothing said so; main waited on it for ever).
#[test]
fn a_halted_thread_reports_where_it_stopped() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    let ran = source.find("run_at(c,t->entry);").expect("thread entry");
    let report = "if(c->halted&&!InterlockedCompareExchange(&lifecycle_fault,0,0))\
                  report_thread(\"halted\",t->id,c);";
    assert!(source[ran..].contains(report));
    let body = &source[source.find("static void report_thread(").expect("report")..];
    let body = &body[..body.find("#define LX_SLOT_SPIN_MICROS").expect("transport")];
    assert!(body.contains(
        "lift thread %s thread=%llu address=%llx class=%u%s rip=%llx source=%llx kind=%u"
    ));
    assert!(body.contains("lift thread %s returns (rsp offset:address)"));
    assert_eq!(body.matches("WriteFile(").count(), 2, "report, profile");
    assert!(!body.contains("fprintf("));
    // The developer's periodic view of running threads uses the same report, and a thread's
    // state is not read after the thread has let go of it.
    assert!(body.contains("getenv(\"PSXRS_LIFT_WHERE\")"));
    assert!(body.contains("report_thread(\"running\",i,threads[i].cpu)"));
    assert!(source.contains("threads[1].cpu=&c;"), "main is watched too");
    let end = "EnterCriticalSection(&thread_lock);t->done=1;t->cpu=0;";
    let free = "if(t->detached)free_thread(t);LeaveCriticalSection(&thread_lock);_aligned_free(c);";
    assert!(source.contains(end) && source.contains(free));
}
