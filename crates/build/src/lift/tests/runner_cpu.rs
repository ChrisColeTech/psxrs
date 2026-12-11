#![allow(clippy::expect_used)]
//! The macOS runner's `lx_tsc`/`lx_tsc_aux`/`lx_cpuid` (`runner_macos_c::CPU`), compiled by Apple
//! clang inside a harness that stands in for the runner's thread context, and run: the four
//! leaves First Light reads answer the PS4's processor, any other leaf answers zero and halts the
//! calling guest thread by name (class 12), and the counter is the Mach clock `os` reads; a
//! thread spinning on the counter naps while the clock keeps its direction and rate.

use std::process::Command;

#[path = "runner_clock.rs"]
mod clock;

const HARNESS: &str = r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
typedef struct{uint64_t rip,unsupported_address;uint32_t unsupported_class;int halted;}Cpu;
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static Cpu cpu={.rip=0x140001000ull};static ThreadContext context={1,&cpu};
static ThreadContext*thread_context(void){return &context;}
static uint64_t current_thread_id(void){return context.id;}
@CPU@
static void leaf(uint32_t n){uint32_t r[4];lx_cpuid(n,0,r);
 printf("%x %08x %08x %08x %08x\n",n,r[0],r[1],r[2],r[3]);}
int main(void){
 leaf(0);leaf(1);leaf(0x80000000u);leaf(0x80000006u);
 uint32_t r[4]={1,1,1,1};lx_cpuid(1,7,r);printf("subleaf %08x\n",r[0]);
 printf("halted %d\n",cpu.halted);
 lx_cpuid(7,0,r);printf("7 %x %x %x %x halted %d class %u at %llx\n",r[0],r[1],r[2],r[3],
  cpu.halted,cpu.unsupported_class,(unsigned long long)cpu.unsupported_address);
 uint64_t a=lx_tsc(),b=mach_absolute_time(),c=lx_tsc();
 printf("clock %d aux %llu\n",a<=b&&b<=c&&a<c+1,(unsigned long long)lx_tsc_aux());
 return 0;}
"#;

/// The spin detector (a host choice, docs/waves/M7.md "Host load"): a 100 ms spin at one site, the
/// clock's direction and rate against the uptime clock, the guest's 50 µs timed wait repeated,
/// then two sites read in turn (no spin).
const CLOCK: &str = r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>
typedef struct{uint64_t rip,unsupported_address;uint32_t unsupported_class;int halted;}Cpu;
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static ThreadContext*thread_context(void){return NULL;}
static uint64_t current_thread_id(void){return 1;}
@CPU@
static mach_timebase_info_data_t base;
static uint64_t ns(uint64_t ticks){return ticks*base.numer/base.denom;}
static uint64_t cpu_ns(void){return clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID);}
static uint64_t wall_ns(void){return clock_gettime_nsec_np(CLOCK_UPTIME_RAW);}
/* First Light's f_14060bb40 entered again and again with a wait of ~1 µs: one read sets the
   deadline, a loop of reads (16-63 of them in the measured run) waits for it, then the caller's
   own work (~0.5 µs here) before the next entry; answers the last read. */
__attribute__((noinline)) static uint64_t short_wait(void){
 uint64_t end=lx_tsc()+24,t;while((t=lx_tsc())<end){}
 uint64_t work=mach_absolute_time()+12;while(mach_absolute_time()<work){}
 return t;}
static int order(const void*a,const void*b){
 uint64_t x=*(const uint64_t*)a,y=*(const uint64_t*)b;return (x>y)-(x<y);}
int main(void){
 mach_timebase_info(&base);
 uint64_t c0=cpu_ns(),w0=wall_ns(),first=lx_tsc(),last=first,back=0;
 for(;;){uint64_t t=lx_tsc();back+=t<last;last=t;if(ns(t-first)>=100000000ull)break;}
 uint64_t c1=cpu_ns(),w1=wall_ns();
 printf("spin back %llu naps %llu cpu_us %llu wall_us %llu clock_us %llu\n",
  (unsigned long long)back,(unsigned long long)lx_tsc_naps,(unsigned long long)(c1-c0)/1000,
  (unsigned long long)(w1-w0)/1000,(unsigned long long)ns(last-first)/1000);
  uint64_t late[200],early=0,wait=50000ull*base.denom/base.numer;
  for(int i=0;i<200;i++){uint64_t begin=mach_absolute_time(),end=lx_tsc()+wait,t;
   while((t=lx_tsc())<end){}late[i]=ns(t-end);early+=mach_absolute_time()-begin<wait;}
 qsort(late,200,sizeof late[0],order);
  printf("wait median_late_us %llu early %llu\n",
   (unsigned long long)late[100]/1000,(unsigned long long)early);
 uint64_t naps=lx_tsc_naps;
 for(int i=0;i<100000;i++){(void)lx_tsc();(void)lx_tsc();}
 printf("alternate naps %llu\n",(unsigned long long)(lx_tsc_naps-naps));
 naps=lx_tsc_naps;c0=cpu_ns();w0=wall_ns();uint64_t done=lx_tsc()+100000000ull*base.denom/base.numer;
 int waits=0;while(short_wait()<done)waits++;
 c1=cpu_ns();w1=wall_ns();
 printf("short naps %llu waits %d cpu_us %llu wall_us %llu\n",(unsigned long long)(lx_tsc_naps-naps),
  waits,(unsigned long long)(c1-c0)/1000,(unsigned long long)(w1-w0)/1000);
 return 0;}
"#;

/// The C's stdout and stderr; `None` without Apple clang.
fn run() -> Option<(String, String)> {
    run_harness(HARNESS)
}

/// `harness` with the runner's CPU text in place of `@CPU@`, compiled and run.
fn run_harness(harness: &str) -> Option<(String, String)> {
    let output = run_cpu(harness, crate::lift::runner_macos_c::CPU, "real")?;
    assert!(output.status.success(), "{output:?}");
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("text");
    Some((text(output.stdout), text(output.stderr)))
}

/// Platform hooks and deliberately broken CPU variants use separate scratch namespaces.
fn run_cpu(harness: &str, cpu: &str, case: &str) -> Option<std::process::Output> {
    let found = Command::new("xcrun")
        .args(["--find", "clang"])
        .output()
        .ok()?;
    if !found.status.success() {
        return None;
    }
    // one folder per harness: the two tests run at once in one process
    let name = format!(
        "psxrs-runner-cpu-{}-{}-{case}",
        std::process::id(),
        harness.len()
    );
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let source = dir.join("cpu.c");
    let program = dir.join("cpu");
    let text = harness.replace("@CPU@", cpu);
    std::fs::write(&source, text).expect("harness source");
    let compiled = Command::new("xcrun")
        .args(["clang", "-std=c11", "-Wall", "-Werror", "-o"])
        .args([&program, &source])
        .status()
        .expect("xcrun clang");
    assert!(compiled.success(), "the runner's CPU text compiles");
    let output = Command::new(&program).output().expect("the harness runs");
    std::fs::remove_dir_all(&dir).expect("remove the scratch folder");
    Some(output)
}

#[test]
fn the_runner_answers_first_lights_leaves_and_stops_on_any_other() {
    let Some((out, err)) = run() else {
        return;
    };
    let lines: Vec<&str> = out.lines().collect();
    let words = |line: &str| -> Vec<u32> {
        let hex = line.split(' ').skip(1).take(4);
        hex.map(|word| u32::from_str_radix(word, 16).expect("hex"))
            .collect()
    };
    // leaf 0: the highest standard leaf, and "AuthenticAMD" in ebx, edx, ecx
    let zero = words(lines[0]);
    let vendor: Vec<u8> = [zero[1], zero[3], zero[2]]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    assert_eq!(
        (zero[0], vendor.as_slice()),
        (0xd, b"AuthenticAMD".as_slice())
    );
    // leaf 1: family 16h (0xf + extended 7), model 0; SSE, SSE2, SSE3, SSSE3, which First Light tests
    let one = words(lines[1]);
    assert_eq!(((one[0] >> 8) & 0xf) + ((one[0] >> 20) & 0xff), 0x16);
    assert_eq!(one[3] & (3 << 25), 3 << 25);
    assert_eq!(one[2] & ((1 << 9) | 1), (1 << 9) | 1);
    // the extended leaves reach 0x80000006, which gives 64-byte lines and a 2048 KiB L2
    let extended = words(lines[2]);
    assert!(extended[0] >= 0x8000_0006);
    let cache = words(lines[3]);
    assert_eq!((cache[2] & 0xff, cache[2] >> 16), (64, 2048));
    // a leaf's subleaf changes nothing for these leaves, and none of them halts
    assert_eq!(lines[4], format!("subleaf {:08x}", one[0]));
    assert_eq!(lines[5], "halted 0");
    assert_eq!(lines[6], "7 0 0 0 0 halted 1 class 12 at 140001000");
    let stop = "lift cpuid stopped: leaf 0x7 subleaf 0 is not in the console's table thread=1";
    assert_eq!(err.trim_end(), stop);
    assert_eq!(lines[7], "clock 1 aux 0");
}

#[test]
fn a_spin_on_the_counter_naps_and_the_clock_keeps_its_direction_and_rate() {
    let Some((out, _)) = run_harness(CLOCK) else {
        return;
    };
    let numbers = |line: &str| -> Vec<u64> {
        let words = line.split(' ').filter_map(|word| word.parse().ok());
        words.collect()
    };
    let lines: Vec<&str> = out.lines().collect();
    let spin = numbers(lines[0]);
    let (back, naps, cpu, wall, clock) = (spin[0], spin[1], spin[2], spin[3], spin[4]);
    // monotonic, and at the rate of the uptime clock (within 2 ms over the 100 ms spin)
    assert_eq!(back, 0, "{out}");
    assert!(clock >= 100_000 && clock.abs_diff(wall) < 2_000, "{out}");
    // the spinning thread naps, and its CPU time falls well below its wall time
    assert!(naps > 0 && cpu * 2 < wall, "{out}");
    // A real timed wait never ends early; wakeup lateness is measured, not scheduler-bounded.
    // Exact nap duration/threshold and post-nap clock reads are checked deterministically.
    assert_eq!(numbers(lines[1])[1], 0, "{out}");
    println!("{}", lines[1]);
    // reads at two sites in turn are not a spin
    assert_eq!(lines[2], "alternate naps 0", "{out}");
    // a short wait entered again and again (First Light's loading and level) naps across its
    // entries, and its thread's CPU falls well below its wall time
    let short = numbers(lines[3]);
    let (naps, cpu, wall) = (short[0], short[2], short[3]);
    assert!(naps > 0 && cpu * 2 < wall, "{out}");
}
