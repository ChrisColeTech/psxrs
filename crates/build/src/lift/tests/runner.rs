use super::*;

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
    assert!(!source.contains("VirtualFree(guest_base"));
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
    assert!(source.contains("guest<LX_GUEST_SIZE?\"guest\":\"outside-guest\""));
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
