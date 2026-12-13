//! Compile the Mac runner's actual entry, hook, shutdown and report code
//! around a CPU-only dispatcher. No mappings, guest image or window.

use std::process::Command;

const HARNESS: &str = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <pthread.h>
#include <unistd.h>
#define LX_STACK 0
#define LX_GUEST_BOUND 0
#define LX_GUEST_SIZE 1
#define LX_SENTINEL 0
typedef struct {
 uint64_t gpr[16],memory_base,memory_size,stack_base,stack_size,rip;
 uint64_t boundary_address,boundary_callsite,unsupported_address,dispatch_source;
 unsigned halted,boundary_hit,unsupported_class,dispatch_kind;
} Cpu;
typedef struct {int (*hook)(uint32_t,uint64_t*);} LxHost;
typedef struct {uint64_t id;Cpu*cpu;int live;} ThreadContext;
static ThreadContext threads[2];
static pthread_key_t context_key;
static const LxHost *lx_host;
static volatile int lifecycle_fault;
static unsigned char data[512],*guest_base;
static const uint64_t inits[]={0};
static uint64_t current_thread_id(void){return 1;}
#define lx_mxcsr_load(c) ((void)0)
#define lx_mxcsr_fold(c) ((void)0)
#define lx_load_raw(c,a,n) (0ull)
#define lx_load(c,a,n) lx_load_raw(c,a,n)
#define setup_tls(c,n) 0
#define commit_guest(a,n,p) 1
#define load_modules() 0
#define bind_imports() 0
#define output printf
static void cpu_start(Cpu*c){memset(c,0,sizeof *c);}
@ENDING@
@HOOK@
@REPORT@
static const char*mode;
static int answer(uint32_t id,uint64_t*gpr){
 if(!strcmp(mode,"nested"))threads[1].cpu->halted=1;
 if(!strcmp(mode,"resume"))return 1;
 if(!strcmp(mode,"fallback"))return 0;
 return -1;}
static void run_at(Cpu*c,uint64_t at){
 if(!strcmp(mode,"boundary")){c->boundary_hit=1;c->halted=2;return;}
 if(!strcmp(mode,"guest")){lifecycle_fault=1;c->halted=1;return;}
 if(!strcmp(mode,"worker")){Cpu other={0};other.halted=1;report_thread("halted",2,&other);}
 if(!strcmp(mode,"import")){lx_ending(c);return;}
 int h=lx_hook(c,4);if(c->halted)return;
 puts(h?"resumed":"fell through");}
@RUNNER@
int main(int argc,char**argv){
 if(argc!=2||lx_runner_lifecycle_v2!=2||pthread_key_create(&context_key,0))return 2;
 mode=argv[1];guest_base=data;LxHost host={answer};
 int result=lx_runner_run(&host,strcmp(mode,"boundary")!=0);
 printf("result %d\n",result);return 0;}
"#;

fn part<'a>(text: &'a str, from: &str, until: &str) -> Option<&'a str> {
    let body = &text[text.find(from)?..];
    Some(body.split_once(until)?.0)
}

#[test]
fn cancelled_hooks_halt_before_either_continuation_and_only_host_end_returns_minus_one() {
    let transport = super::super::TRANSPORT;
    let ending = part(transport, "static void lx_park", "/* Where a nonlocal").unwrap();
    let hook = part(transport, "int lx_hook(", "void lx_trace_instruction").unwrap();
    let report = super::FAULT
        .split_once("/* A guest window fault")
        .unwrap()
        .0;
    let entry = &super::MAIN[super::MAIN
        .find("const int lx_runner_lifecycle_v2")
        .unwrap()..];
    let source = HARNESS
        .replace("@ENDING@", ending)
        .replace("@HOOK@", hook)
        .replace("@REPORT@", report)
        .replace("@RUNNER@", entry)
        .replace("@ENTRY@", "40")
        .replace("@STACK@", "256")
        .replace("@BOUNDARY@", "10")
        .replace("@CALLSITE@", "20")
        .replace("@ARGC@", "1");
    let folder = std::env::temp_dir().join(format!("mac-lifecycle-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("test.c");
    let binary = folder.join("test");
    std::fs::write(&file, source).unwrap();
    let built = Command::new("xcrun")
        .args(["clang", "-std=c11", "-Wall", "-Werror", "-o"])
        .arg(&binary)
        .arg(file)
        .output()
        .unwrap();
    std::fs::remove_file(folder.join("test.c")).unwrap();
    assert!(built.status.success(), "{built:?}");
    for (case, result, continuation, fault) in [
        ("cancel", -1, "", false),
        ("import", -1, "", false),
        ("resume", 0, "resumed", false),
        ("fallback", 0, "fell through", false),
        ("boundary", 0, "", false),
        ("guest", 1, "", true),
        ("nested", 1, "", true),
        ("worker", 1, "", true),
    ] {
        let output = Command::new(&binary).arg(case).output().unwrap();
        assert!(output.status.success(), "{case}: {output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(
            text.ends_with(&format!("result {result}\n")),
            "{case}: {text}"
        );
        assert_eq!(
            text.contains("resumed"),
            continuation == "resumed",
            "{case}"
        );
        assert_eq!(
            text.contains("fell through"),
            continuation == "fell through",
            "{case}"
        );
        let log = String::from_utf8(output.stderr).unwrap();
        assert_eq!(log.contains("lift thread halted"), fault, "{case}: {log}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}
