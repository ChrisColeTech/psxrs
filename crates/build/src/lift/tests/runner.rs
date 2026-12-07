use super::*;

#[path = "runner_protect.rs"]
mod protect;
#[path = "runner_sampler.rs"]
mod sampler;
#[path = "runner_threads.rs"]
mod threads;
#[path = "runner_track.rs"]
mod track;

fn manifest(initializers: &[u64]) -> NativeManifest {
    let json = serde_json::json!({
        "schema": 1, "backend": "lift", "console": "PS4", "title": "t", "title_id": "TEST00003",
        "image_sha256": "", "modules": [], "exports": [], "imports": [], "patches": [],
        "fallbacks": [],
        "runtime": {
            "initializers": initializers, "finalizers": [], "tls_callbacks": [], "main": 0x40_0000,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    });
    serde_json::from_value(json).expect("manifest")
}

/// Module initializers are called in manifest order with rdi, rsi and rdx cleared, as the native
/// backend calls them with zero arguments: libc's init routine tail-calls a non-zero rdx.
#[test]
fn initializers_run_in_order_with_zero_arguments() {
    let source = source(&manifest(&[0x1_4200_0000, 0x1_4170_0000]), 0x40_0000).expect("source");
    let table = source.find("inits[]={").expect("initializer table");
    let first = source[table..]
        .find("0x142000000ull")
        .expect("libc initializer");
    let second = source[table..]
        .find("0x141700000ull")
        .expect("second initializer");
    assert!(first < second);
    assert!(source.contains("{c.gpr[7]=0;c.gpr[6]=0;c.gpr[2]=0;run_at(&c,inits[i]);}"));
}

/// Main's stop is reported before the other guest threads are joined: a thread parked in a host
/// wait is released only by `lift-run`'s lifecycle stop, which follows `DONE` (session 5:
/// inFAMOUS's main halted while two threads sat in `scePthreadCondWait`, and the run hung idle
/// without saying why).
#[test]
fn main_reports_done_before_joining_threads() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    let done = source.find("output(\"DONE").expect("DONE line");
    let join = source.rfind("stop_threads();").expect("stop_threads call");
    assert!(done < join);
    // Service threads may still answer requests after DONE; process exit releases the memory.
    // (`UNMAP` decommits a range at `guest_base+a`; the reservation itself is never freed.)
    assert!(!source.contains("VirtualFree(guest_base,"));
    assert!(source.contains(
        "if(WaitForSingleObject(threads[i].handle,0)!=WAIT_OBJECT_0)TerminateThread(threads[i].handle,0);"
    ));
}

/// A request claims any free transport slot and the reader finds it by id: with slots chosen as
/// `id % LX_PENDING`, a request whose slot held a parked condition wait blocked forever before
/// it was sent (session 5: inFAMOUS idled at 1,616 imports, main with no import in flight and
/// six threads in `scePthreadCondWait`).
#[test]
fn requests_never_wait_on_a_parked_slot() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    assert!(!source.contains("&pending[id%LX_PENDING]"));
    assert!(source.contains("while(!(p=find_slot(0)))"));
    assert!(source.contains("Pending*p=find_slot(id);"));
}

/// A request's thread handle is closed at once. Kept, it kept the finished thread's object until
/// the process's end: one per request, so a run's end and every process query slowed with them.
#[test]
fn a_request_thread_leaves_no_handle_behind() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    assert!(source.contains("_beginthreadex(0,0,service_request,copy,0,0)"));
    assert!(source.contains("if(service)CloseHandle((HANDLE)service);else free(copy);"));
}

/// The thread-destructor hook (`DTORS`) is recorded and called on each guest thread after its
/// entry returns, keeping the entry's result (Burst Re:Newal's libc registers one first thing).
#[test]
fn the_thread_exit_hook_runs_on_the_finishing_thread() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    assert!(source.contains("!strcmp(op,\"DTORS\")"));
    let start = source.find("guest_start(void*value)").expect("guest_start");
    let body = &source[start..];
    let result = body.find("t->result=c->gpr[0];").expect("result kept");
    let hook = body.find("run_at(c,hook);").expect("hook runs");
    let done = body.find("t->done=1;").expect("done");
    assert!(result < hook && hook < done);
}

/// After the hook, a finishing thread asks the runtime for its key destructors (a request shaped
/// like an import's, 25 fields, under the runtime's own index) and runs each on itself with its
/// value, before it is marked done.
#[test]
fn key_destructors_run_on_the_finishing_thread_after_the_hook() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    assert!(source.contains("#define LX_KEY_NEXT 0xffffffffu"));
    let request = format!("\"CALL %u 0 %llx{} %llx\",LX_KEY_NEXT", " 0".repeat(17));
    assert!(
        source.contains(&request),
        "the request has an import's shape"
    );
    assert!(source.contains("c->gpr[7]=lx_load(c,out+8,8);run_at(c,destructor);"));
    let start = source.find("guest_start(void*value)").expect("guest_start");
    let body = &source[start..];
    let hook = body.find("run_at(c,hook);").expect("hook runs");
    let keys = body
        .find("run_key_destructors(c,base);")
        .expect("destructors");
    let done = body.find("t->done=1;").expect("done");
    assert!(hook < keys && keys < done);
}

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
    assert!(body.contains("lift thread %s thread=%llu address=%llx class=%u rip=%llx"));
    assert!(body.contains("lift thread %s returns (rsp offset:address)"));
    // One for the report, one for the profile (`PSXRS_LIFT_PROFILE`).
    assert_eq!(body.matches("WriteFile(").count(), 2);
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

/// An import's slot is bound to the symbol's address plus the relocation's addend (a type_info
/// in the title points 0x10 into libc's `__class_type_info` vtable).
#[test]
fn an_import_slot_is_bound_with_its_addend() {
    let mut manifest = manifest(&[]);
    let import = serde_json::json!({
        "requester": "eboot.bin", "slot": 0x1_4000_1000u64, "nid": "NID", "library": "libc",
        "resolution": "missing", "provider": null, "symbol_kind": 1, "relocation_kind": 1,
        "addend": 16
    });
    manifest.imports = vec![serde_json::from_value(import).expect("import")];
    let source = source(&manifest, 0x40_0000).expect("source");
    assert!(source.contains("{0x140001000ull,0x0ull,16ll,\"NID\"},"));
    assert!(source.contains("typedef struct{uint64_t slot,target;int64_t addend;const char*nid;}"));
    assert!(source.contains("guest_base+imports[i].slot)=t+(uint64_t)imports[i].addend;"));
}

/// `getargc`/`getargv` answer from `constants::guest`; the runner must build the argument block
/// where those constants say it is: the name at the stack base + 0x100, the block {count, vector}
/// 0x20 after it, so `argv[0]`'s slot is 8 bytes into the block.
#[test]
fn the_argument_block_is_where_the_constants_say() {
    use crate::constants::guest;
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    assert!(source.contains(&format!("#define LX_STACK {:#x}ull", guest::STACK_BASE)));
    assert!(source.contains(&format!(
        "uint64_t params=LX_STACK+{:#x};",
        guest::PARAMETERS_OFFSET
    )));
    assert!(source.contains(&format!(
        "uint64_t argv[4]={{{},params,0,0}};",
        guest::ARGUMENT_COUNT
    )));
    assert!(source.contains("memcpy(guest_base+params+0x20,argv,sizeof(argv));"));
    assert_eq!(guest::ARGUMENT_VECTOR, 0x3_0000_0128);
}

/// The guest window's regions do not overlap for every thread the runner admits, and the map
/// area holds a PS5 title's 13,824 MiB. With 64 threads at a 16 MiB TLS stride from
/// `0x200000000`, thread 17's TLS was the host-data page (`0x210000000`) and thread 33's the
/// start of the map area (`0x220000000`), which itself had 3.5 GiB of room.
#[test]
fn the_guest_regions_do_not_overlap() {
    let source = source(&manifest(&[]), 0x40_0000).expect("source");
    let value = |name: &str| -> u64 {
        let define = format!("#define {name} ");
        let start = source.find(&define).expect("define") + define.len();
        let text: String = source[start..]
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric())
            .collect();
        let digits = text.trim_end_matches("ull");
        match digits.strip_prefix("0x") {
            Some(hex) => u64::from_str_radix(hex, 16).expect("hex"),
            None => digits.parse().expect("decimal"),
        }
    };
    let threads = value("LX_THREADS");
    let (tls, data, stack) = (value("LX_TLS"), value("LX_DATA"), value("LX_STACK"));
    let (map, size) = (value("LX_MAP"), value("LX_GUEST_SIZE"));
    // lift-run accesses no address outside the largest window (W-ABI: PS4's is 256 GiB)
    assert!(size == 0x40_0000_0000 && size <= crate::constants::guest::WINDOW_SIZE);
    let tls_end = tls + threads * value("LX_TLS_STRIDE");
    let stack_end = stack + threads * value("LX_STACK_STRIDE");
    assert!(threads >= 256);
    assert!(
        data + crate::lift::runner_c::LX_DATA_SIZE <= tls,
        "host data inside TLS"
    );
    assert!(tls_end <= stack, "TLS runs into the stacks");
    assert!(stack_end <= map, "stacks run into the map area");
    assert!(size - map >= 16 << 30, "map area under 16 GiB");
    assert!(source.contains("static volatile LONG64 map_next=(LONG64)LX_MAP;"));
    assert!(source.contains("if(end<base||end>LX_GUEST_SIZE)return 0;"));
}
