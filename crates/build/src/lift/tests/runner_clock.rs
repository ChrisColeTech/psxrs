//! Execute the real spin detector with controlled platform inputs, not a second policy model.

const POLICY: &str = r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
#include <mach/mach_time.h>
#include <time.h>
typedef struct{uint64_t rip,unsupported_address;uint32_t unsupported_class;int halted;}Cpu;
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static ThreadContext*thread_context(void){return NULL;}
static uint64_t current_thread_id(void){return 1;}
static uint64_t ticks,wake_ticks,requests;
static int bad_sleep,sleep_result;
static const void*fake_site;
static const char sites[3]={0};
static uint64_t fake_time(void){return ticks;}
static int fake_sleep(const struct timespec*nap,struct timespec*remaining){
 bad_sleep|=nap->tv_sec!=0||nap->tv_nsec!=20000l||remaining!=NULL;
 requests++;ticks+=wake_ticks;return sleep_result;}
#define mach_absolute_time fake_time
#define nanosleep fake_sleep
#define __builtin_return_address(n) fake_site
@CPU@
#undef mach_absolute_time
#undef nanosleep
#undef __builtin_return_address
static void reset(void){
 ticks=100;wake_ticks=480;requests=0;bad_sleep=0;sleep_result=0;
 memset(lx_tsc_sites,0,sizeof lx_tsc_sites);memset(lx_tsc_at,0,sizeof lx_tsc_at);
 lx_tsc_site=NULL;lx_tsc_naps=0;lx_tsc_run=0;lx_tsc_old=0;}
static uint64_t read_site(unsigned site,uint64_t advance){
 fake_site=&sites[site];ticks+=advance;return lx_tsc();}
#define CHECK(test,why) do{if(!(test)){puts(why);return 1;}}while(0)
int main(void){
 reset();read_site(0,1);
 for(unsigned i=0;i<31;i++)read_site(0,1);
 CHECK(!requests,"early nap");
 /* A requested 20 us nap may wake much later. The returned clock must include that delay. */
 wake_ticks=6000;uint64_t before=ticks,now=read_site(0,1);
 CHECK(requests==1&&lx_tsc_naps==1,"nap threshold");
 CHECK(!bad_sleep,"nap request");
 CHECK(now==ticks&&now==before+1+wake_ticks,"fresh post-nap clock");
 for(unsigned i=0;i<31;i++)read_site(0,1);
 CHECK(requests==1,"run reset after nap");
 read_site(0,1);CHECK(requests==2,"second nap threshold");

 reset();read_site(0,1);
 for(unsigned i=0;i<31;i++)read_site(0,1);
 read_site(0,48);CHECK(!requests,"gap boundary");
 for(unsigned i=0;i<31;i++)read_site(0,1);
 CHECK(!requests,"gap resets run");
 read_site(0,1);CHECK(requests==1,"run resumes after gap");

 reset();read_site(0,1);read_site(1,1);
 for(unsigned i=0;i<31;i++)read_site(1,1);
 read_site(2,1);read_site(2,1);
 CHECK(!requests,"new site resets run");

 reset();
 for(unsigned i=0;i<1000;i++){read_site(0,1);read_site(1,1);}
 CHECK(!requests,"alternating sites");
 /* Re-enter short waits: the deadline site does not erase the loop site's accumulated run. */
 reset();read_site(0,1);read_site(1,1);
 for(unsigned i=0;i<32;i++){read_site(1,1);read_site(0,1);read_site(1,1);}
 CHECK(requests==1,"short waits accumulate");

 /* Interrupted sleeps still return an actual clock sample, not a fabricated full nap. */
 reset();wake_ticks=7;sleep_result=-1;read_site(0,1);
 for(unsigned i=0;i<31;i++)read_site(0,1);
 before=ticks;now=read_site(0,1);
 CHECK(requests==1&&now==ticks&&now==before+8,"interrupted sleep clock");

 /* Guest deadline loop with oversleep: one nap, accurate observed lateness, no synthetic time. */
 reset();wake_ticks=6000;uint64_t deadline=read_site(0,1)+1200;
 unsigned reads=0;
 do{now=read_site(0,1);CHECK(++reads<2000,"deadline terminates");}while(now<deadline);
 CHECK(requests==1&&now==ticks&&now>=deadline,"deadline after delayed wake");
 puts("clock policy passed");return 0;}
"#;

#[test]
fn spin_policy_and_deadline_reads_are_independent_of_wakeup_latency() {
    let Some(output) = super::run_cpu(POLICY, crate::lift::runner_macos_c::CPU, "policy") else {
        return;
    };
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"clock policy passed\n");
}

#[test]
fn clock_policy_rejects_broken_threshold_request_and_stale_time() {
    let cpu = crate::lift::runner_macos_c::CPU;
    for (case, from, to, failure) in [
        (
            "threshold",
            "SPIN_READS 32u",
            "SPIN_READS 64u",
            "nap threshold",
        ),
        ("duration", "NAP_NS 20000l", "NAP_NS 200000l", "nap request"),
        (
            "stale",
            "now=mach_absolute_time();}",
            "}",
            "fresh post-nap clock",
        ),
    ] {
        assert_eq!(cpu.matches(from).count(), 1, "unique mutation site: {case}");
        let broken = cpu.replace(from, to);
        let Some(output) = super::run_cpu(POLICY, &broken, case) else {
            return;
        };
        assert_eq!(output.status.code(), Some(1), "{case}: {output:?}");
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), failure);
    }
}
