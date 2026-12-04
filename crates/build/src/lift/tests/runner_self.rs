//! `scePthreadSelf` in a run that continues into the game is answered inside the image, with the
//! id the thread's requests carry, which is what the host answers. `PSXRS_LIFT_PROBE` compiles
//! the real runner. The guest calls `scePthreadSelf` (import 0) and then another import (1),
//! whose request shows the id the host knows the thread by.

use super::{LIMIT, Runner, request};

const CALLS: usize = 3;
/// Every thread, main too, calls `scePthreadSelf` `CALLS` times, passes the last answer to the
/// other import in rdi, and returns the sum of its answers.
const GUEST: &str = r#"#include "psxrs_cpu.h"
static void import(Cpu*c,unsigned x){c->gpr[4]-=8;lx_store(c,c->gpr[4],8,0x400010ull);lx_host_import(c,x);}
void lx_dispatch(Cpu*c){
  /* A request reads four stack arguments, so there must be stack above rsp. */
  uint64_t sum=0,top=c->gpr[4];c->gpr[4]-=0x100;
  for(int i=0;i<3;i++){import(c,0);if(c->halted)return;sum+=c->gpr[0];}
  c->gpr[7]=c->gpr[0];import(c,1);c->gpr[0]=sum;c->gpr[4]=top;lx_import_return(c);}
"#;

fn import(library: &str, nid: &str, slot: u64) -> serde_json::Value {
    serde_json::json!({
        "requester": "eboot.bin", "slot": slot, "nid": nid, "library": library,
        "resolution": "missing", "provider": null, "symbol_kind": 2, "relocation_kind": 1,
        "addend": 0
    })
}

/// A runner whose import 0 is `library`'s `scePthreadSelf` and import 1 is another function.
fn start(name: &str, library: &str, variables: &[(&str, &str)]) -> Runner {
    let mut manifest = super::super::manifest(&[]);
    manifest.imports = serde_json::from_value(serde_json::json!([
        import(library, "aI+OeCz8xrQ", 0x10_0000),
        import("libzzz", "OTHER", 0x10_0008),
    ]))
    .expect("imports");
    let source = super::super::source(&manifest, 0x40_0000).expect("source");
    let load = "if(load_modules())return 3;";
    let pages = "if(!commit_guest(0x100000,0x1000,PAGE_READWRITE))return 3;";
    assert!(source.contains(load));
    Runner::start_source(name, &source.replace(load, pages), GUEST, variables)
}

/// The import a request calls and its first argument.
fn call(line: &str) -> (u32, u64) {
    let words: Vec<_> = line.split(' ').collect();
    assert_eq!((words[0], words[3]), ("REQ", "CALL"), "{line}");
    let argument = u64::from_str_radix(words[6], 16).expect("argument");
    (words[4].parse().expect("import"), argument)
}

fn thread(line: &str) -> u64 {
    let word = line.split(' ').nth(2).expect("thread");
    u64::from_str_radix(word, 16).expect("thread")
}

fn probing() -> bool {
    std::env::var_os("PSXRS_LIFT_PROBE").is_some()
}

/// A run that does not continue, or is traced, never sets the index, and an ended run's thread
/// stops before it. The index is taken from the import's target, so both bases must agree.
#[test]
fn the_image_answers_only_after_the_end_check_and_only_in_an_untraced_run() {
    let source = super::super::source(&super::super::manifest(&[]), 0x40_0000).expect("source");
    let first = "{lx_ending(c);return;}\
                 if(answers_self(c,x)||answers_sync(c,x)||answers_mutex(c,x)||answers_agc(c,x)\
                 ||answers_gnm(c,x)\
                 ||answers_yield(c,x))return;";
    assert!(source.contains(first));
    assert!(source.contains("static uint32_t self_index=UINT32_MAX;"));
    let unless = "if(!getenv(\"PSXRS_X5_CONTINUE\")||getenv(\"PSXRS_X5_IMPORT_TRACE\")\
                  ||getenv(\"PSXRS_THREAD_TRACE\"))return;";
    let start = source.find("static void start_self(void){").expect("start");
    assert!(source[start..].starts_with(&format!("static void start_self(void){{{unless}")));
    let base = format!("#define LX_HOST_BASE {:#x}ull", super::super::HOST_BASE);
    assert!(source.contains(&base));
}

/// The image's mutex protocol uses os's word layout, seal, answer and call order, and the host's
/// index for its calls; it is off in the runs that are compared or traced.
#[test]
fn the_runner_and_os_agree_on_the_mutex_protocol() {
    use os::startup_mutex::image::{PROTOCOL, RETRY, SEAL};
    let source = super::super::source(&super::super::manifest(&[]), 0x40_0000).expect("source");
    let slow = crate::cli::lift_run::lift_protocol::imports::MUTEX_SLOW_INDEX;
    for line in [
        format!("#define LX_MUTEX_SEAL {SEAL:#x}ull"),
        format!("#define LX_MUTEX_RETRY {RETRY:#x}ull"),
        format!("#define LX_MUTEX_SLOW {slow:#x}u"),
        "#define LX_MUTEX_WORD 0x60".to_owned(),
        "#define LX_MUTEX_MAGIC 0x68".to_owned(),
        "#define LX_MUTEX_KIND 0x70".to_owned(),
    ] {
        assert!(source.contains(&line), "{line}");
    }
    let order = "enum{MX_LOCK,MX_TRY,MX_TIMED,MX_UNLOCK,MX_DESTROY,MX_WAIT,MX_TIMEDWAIT};";
    assert!(source.contains(order));
    let wanted = [
        "mutex_lock",
        "mutex_trylock",
        "mutex_timedlock",
        "mutex_unlock",
        "mutex_destroy",
        "cond_wait",
        "cond_timedwait",
    ];
    assert_eq!(PROTOCOL, wanted);
    // F6's make calls follow, at LX_SYNC_MAKE; F6 is opt-in and never beside S7a.
    let make = os::startup_mutex::make::PROTOCOL;
    assert_eq!(make, ["sync_mutex_make", "sync_cond_make"]);
    let index = slow + PROTOCOL.len();
    assert!(source.contains(&format!("#define LX_SYNC_MAKE {index:#x}u")));
    let gate = "static void start_sync(void){if(!getenv(\"PSXRS_LIFT_SYNC\")\
                ||getenv(\"PSXRS_LIFT_MUTEX_IMAGE\")||!getenv(\"PSXRS_X5_CONTINUE\")";
    assert!(source.contains(gate));
    let seals = [SEAL, os::startup_mutex::make::COND_SEAL];
    for seal in seals {
        assert!(source.contains(&format!("{seal:#x}ull")), "{seal:#x}");
    }
    // Off unless asked for (G44): the host answers every mutex call by default.
    let unless = "if(!getenv(\"PSXRS_LIFT_MUTEX_IMAGE\")||!getenv(\"PSXRS_X5_CONTINUE\")\
                  ||getenv(\"PSXRS_X5_IMPORT_TRACE\")||getenv(\"PSXRS_THREAD_TRACE\"))return;";
    assert!(source.contains(&format!("static void start_mutexes(void){{{unless}")));
}

#[test]
fn every_kind_of_thread_gets_its_own_id_without_a_request() {
    if !probing() {
        return;
    }
    let mut runner = start("self-image", "libkernel", &[]);
    let main = runner.line();
    assert_eq!((call(&main), thread(&main)), ((1, 1), 1), "{main}");
    // A created thread, a called one (an invoked function) and one with four arguments.
    for (id, start) in [
        (2, "SPAWN 500000 0 10000 0 0"),
        (3, "INVOKE 500000 0"),
        (4, "FUNCTION 500000 0 0 0 0"),
    ] {
        runner.say(&format!("REQ 77 1 {start}"));
        let mut line = runner.line();
        if id == 2 {
            assert_eq!(line, "RES 77 CALL 2 0");
            line = runner.line();
        }
        assert_eq!((call(&line), thread(&line)), ((1, id), id), "{line}");
        runner.say(&format!("RES {} RETURN I 0", request(&line)));
        // It asks for its destructors next, so it made no other request.
        let end = runner.line();
        assert!(end.contains(" CALL 4294967295 0 "), "{end}");
        runner.say(&format!("RES {} RETURN I 0", request(&end)));
        if id == 2 {
            runner.say("REQ 78 1 JOIN 2");
            assert_eq!(runner.line(), format!("RES 78 CALL 2 {:x}", 2 * CALLS));
        } else {
            let sum = id as usize * CALLS;
            assert_eq!(runner.line(), format!("RES 77 CALL 0 {sum:x}"));
        }
    }
    runner.say(&format!("RES {} RETURN I 0", request(&main)));
    assert!(runner.line().starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
}

/// The host still answers, and so still counts and traces, every call it is asked for.
#[test]
fn traced_runs_and_other_libraries_ask_the_host() {
    if !probing() {
        return;
    }
    for (library, variables) in [
        ("libkernel", &[("PSXRS_X5_IMPORT_TRACE", "1")][..]),
        ("libkernel", &[("PSXRS_THREAD_TRACE", "1")][..]),
        ("libkernel", &[("PSXRS_X5_CONTINUE", "")][..]),
        ("liba", &[][..]),
    ] {
        let mut runner = start("self-host", library, variables);
        let first = runner.line();
        assert_eq!(call(&first).0, 0, "{library} {variables:?}: {first}");
        runner.say(&format!("RES {} RETURN I 5", request(&first)));
        for _ in 1..CALLS {
            let line = runner.line();
            assert_eq!(call(&line).0, 0, "{line}");
            runner.say(&format!("RES {} RETURN I 5", request(&line)));
        }
        let other = runner.line();
        assert_eq!(call(&other), (1, 5), "the host's answer is the guest's");
    }
}

/// The calls the host no longer counts are counted, and the line says whose they are.
#[test]
fn the_progress_switch_counts_the_calls_the_host_does_not_see() {
    if !probing() {
        return;
    }
    let runner = start("self-count", "libkernel", &[("PSXRS_LIFT_PROGRESS", "1")]);
    runner.line();
    let started = std::time::Instant::now();
    let line = format!("lift image: {CALLS} scePthreadSelf answered here, not by the host, in ");
    while !runner.errors().contains(&line) {
        assert!(started.elapsed() < LIMIT, "{}", runner.errors());
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let most = format!("most: {CALLS} (thread 1)");
    assert!(runner.errors().contains(&most), "{}", runner.errors());
}
