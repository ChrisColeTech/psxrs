#![allow(clippy::expect_used)]
//! The macOS runner's guest threads (`runner_macos_c::TRANSPORT`), compiled by Apple clang
//! inside a harness that stands in for the rest of the runner, and run: a thread that calls
//! `scePthreadExit` (`lx_guest_exit`) finishes as one whose entry returned. The exit hook and
//! its key destructors run, its `Cpu` is freed, and a detached one's slot is freed, so more
//! threads than there are slots can exit one after another. Before, each such exit kept its
//! slot and its `Cpu`, and the 255th spawn failed with no free thread.

use std::process::Command;

const HARNESS: &str = r#"#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#define LX_THREADS 256
#define LX_STACK 0x10000ull
#define LX_STACK_STRIDE 0x4000000ull
#define LX_GUEST_BOUND (1ull<<40)
#define EXITS 1
#define HOOK 9
typedef struct{uint64_t gpr[16],memory_base,memory_size,stack_base,stack_size;int halted;}Cpu;
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static pthread_key_t context_key;static unsigned char*guest_base;static int lifecycle_fault;
static pthread_mutex_t thread_lock=PTHREAD_MUTEX_INITIALIZER;
static int made,freed,hooks,destructors;
static ThreadContext*thread_context(void){return pthread_getspecific(context_key);}
static uint64_t current_thread_id(void){ThreadContext*v=thread_context();return v?v->id:0;}
static void lx_park(void){pthread_exit(0);}
static void*commit_guest(uint64_t a,uint64_t n,unsigned p){(void)n;(void)p;
 return (void*)(uintptr_t)(a|1);}
static int setup_tls(Cpu*c,uint64_t id){(void)c;(void)id;return 0;}
static void counted_free(void*p){if(p)__atomic_add_fetch(&freed,1,__ATOMIC_SEQ_CST);free(p);}
void lx_guest_exit(void);
static void run_at(Cpu*c,uint64_t entry){
 if(entry==HOOK){__atomic_add_fetch(&hooks,1,__ATOMIC_SEQ_CST);return;}
 if(entry==EXITS){lx_guest_exit();printf("returned from exit\n");exit(3);}
 c->gpr[0]=entry;}
#define free counted_free
@THREADS@
#undef free
static void report_thread(const char*what,uint64_t id,Cpu*c){(void)c;
 printf("%s %llu\n",what,(unsigned long long)id);}
static void cpu_start(Cpu*c){memset(c,0,sizeof(Cpu));}
static void*cpu_create(uint64_t thread){(void)thread;Cpu*c=malloc(sizeof(Cpu));
 if(c){cpu_start(c);__atomic_add_fetch(&made,1,__ATOMIC_SEQ_CST);}return c;}
static void run_key_destructors(Cpu*c,uint64_t out){(void)out;
 if(!c->halted)__atomic_add_fetch(&destructors,1,__ATOMIC_SEQ_CST);}
static int live(void){int n=0;pthread_mutex_lock(&thread_lock);
 for(int i=0;i<LX_THREADS;i++)n+=threads[i].live;pthread_mutex_unlock(&thread_lock);return n;}
static void settle(void){for(int i=0;i<2000&&live();i++)usleep(1000);}
int main(void){pthread_key_create(&context_key,0);uint64_t id=0,result=0;int halted=0,spawned=0;
 (void)guest_base;lx_guest_set_exit_hook(HOOK);
 for(int i=0;i<600&&lx_guest_spawn(EXITS,0,0,0x4000,1,&id);i++){spawned++;settle();}
 printf("detached exits %d live %d\n",spawned,live());
 int joined=lx_guest_spawn(EXITS,0,0,0x4000,0,&id)&&lx_guest_join(id,&result,&halted);
 printf("exit joined %d halted %d live %d\n",joined,halted,live());
 int returned=lx_guest_spawn(42,0,0,0x4000,0,&id)&&lx_guest_join(id,&result,&halted);
 printf("return joined %d result %llu live %d\n",returned,(unsigned long long)result,live());
 printf("made %d freed %d hooks %d destructors %d\n",made,freed,hooks,destructors);return 0;}
"#;

/// The runner's guest-thread text: from the thread table to the guest-call helpers.
fn threads() -> &'static str {
    let text = super::TRANSPORT;
    let start = text
        .find("/* Guest threads, one per pthread.")
        .expect("threads");
    let end = text.find("int lx_guest_call_function(").expect("calls");
    &text[start..end]
}

/// The harness's stdout; `None` without Apple clang.
fn run() -> Option<String> {
    let found = Command::new("xcrun")
        .args(["--find", "clang"])
        .output()
        .ok()?;
    if !found.status.success() {
        return None;
    }
    let name = format!("psxrs-runner-exit-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let (source, program) = (dir.join("exit.c"), dir.join("exit"));
    std::fs::write(&source, HARNESS.replace("@THREADS@", threads())).expect("harness source");
    let compiled = Command::new("xcrun")
        .args(["clang", "-std=c11", "-Wall", "-Werror", "-o"])
        .args([&program, &source])
        .status()
        .expect("xcrun clang");
    assert!(compiled.success(), "the runner's thread text compiles");
    let output = Command::new(&program).output().expect("the harness runs");
    std::fs::remove_dir_all(&dir).expect("remove the scratch folder");
    assert!(output.status.success(), "{output:?}");
    Some(String::from_utf8(output.stdout).expect("text"))
}

#[test]
fn a_thread_that_exits_finishes_like_one_that_returns() {
    let Some(out) = run() else {
        return;
    };
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines,
        [
            "detached exits 600 live 0",
            "exit joined 1 halted 0 live 0",
            "return joined 1 result 42 live 0",
            "made 602 freed 602 hooks 602 destructors 602",
        ],
        "{out}"
    );
}
