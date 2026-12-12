#[cfg(windows)]
pub mod fault;
#[cfg(windows)]
pub mod halt;

#[cfg(windows)]
pub const HEADER: &str = r#"#include "psxrs_cpu.h"
#include <windows.h>
#include <process.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#define LX_SENTINEL 0x7ffeffffffffffffull
#define LX_KEY_NEXT 0xffffffffu
#define LX_TLS 0x200000000ull
#define LX_DATA 0x1f0000000ull
#define LX_STACK 0x300000000ull
#define LX_MAP 0x800000000ull
#define LX_PENDING 256
#define LX_THREADS 256
#define LX_TLS_STRIDE 0x1000000ull
#define LX_STACK_STRIDE 0x4000000ull
typedef struct{uint64_t slot,target;int64_t addend;const char*nid;}Import;
typedef struct{const char*library,*nid;}Host;
typedef struct{uint64_t id,image,file,memory,alignment;int64_t offset;}Tls;
typedef struct{const char*nid;unsigned off,len;const char*init;int name_pointer;}LxDatum;
static const char*modules[];static const Import imports[];static const Tls tls[];static const uint64_t tls_slots[];
static const LxDatum lx_data[];
static uint64_t host_data(const char*n);
static unsigned char*guest_base;
typedef struct{CRITICAL_SECTION lock;CONDITION_VARIABLE changed;volatile uint64_t id;int done;char text[8192];}Pending;
static CRITICAL_SECTION slot_lock;static CONDITION_VARIABLE slot_free;
static volatile LONG64 thread_exit_hook;
typedef struct{uint64_t id,entry,arg,more[3],stack,result;int halted,detached,done;HANDLE handle;Cpu*cpu;}GuestThread;
static Pending pending[LX_PENDING];static GuestThread threads[LX_THREADS];
static CRITICAL_SECTION output_lock,thread_lock;static volatile LONG64 next_request=0,next_thread=1;
static volatile LONG lifecycle_fault;
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static DWORD context_slot=TLS_OUT_OF_INDEXES;
static PVOID exception_handler;
static ThreadContext*thread_context(void){return context_slot==TLS_OUT_OF_INDEXES?0:(ThreadContext*)TlsGetValue(context_slot);}
static uint64_t current_thread_id(void){ThreadContext*value=thread_context();return value?value->id:0;}
static void output(const char*format,...){va_list args;EnterCriticalSection(&output_lock);va_start(args,format);vprintf(format,args);va_end(args);fflush(stdout);LeaveCriticalSection(&output_lock);}
/* A title's hook (translator emit_hook.rs): this runner answers none, so the guest's own code runs. */
int lx_hook(Cpu*c,uint32_t id){(void)c;(void)id;return 0;}
void lx_trace_instruction(Cpu*c,uint64_t rip,uint64_t flags,uint64_t r0,uint64_t r1,uint64_t r2,uint64_t r3,uint64_t r4,uint64_t r5,uint64_t r6,uint64_t r7){
 static volatile LONG64 count;static uint64_t start;static LONG ready;if(!ready){const char*value=getenv("PSXRS_LIFT_INSTRUCTION_TRACE");start=value?strtoull(value,0,16):UINT64_MAX;InterlockedExchange(&ready,1);}if(rip<start||rip>=start+0x1000)return;
 LONG64 n=InterlockedIncrement64(&count);if(n<=4096||(n%1000000)==0){uint64_t active=0,done=0;for(size_t i=2;i<LX_THREADS;i++){if(threads[i].handle)active|=1ull<<i;if(threads[i].done)done|=1ull<<i;}fprintf(stderr,"lift instruction n=%lld thread=%llu rip=%llx flags=%llx r0=%llx r1=%llx r2=%llx r3=%llx r4=%llx r5=%llx r6=%llx r7=%llx stack=%llx requests=%lld next-thread=%lld fault=%ld active=%llx done=%llx\n",(long long)n,(unsigned long long)current_thread_id(),(unsigned long long)rip,(unsigned long long)flags,(unsigned long long)r0,(unsigned long long)r1,(unsigned long long)r2,(unsigned long long)r3,(unsigned long long)r4,(unsigned long long)r5,(unsigned long long)r6,(unsigned long long)r7,(unsigned long long)lx_load(c,r4,8),(long long)next_request,(long long)next_thread,(long)lifecycle_fault,(unsigned long long)active,(unsigned long long)done);}}
/* Every dispatch comes here, so the variable is read once. 0: not read yet, 1: off, 2: on. Threads
   that read it together store the same values, and each stores the address before the state. */
/* Not static: the dispatch table tests it inline (`lx_dispatch`), so an untraced run makes no
   call here per dispatch (LIFT-SPEED item 6: the call was a quarter of the runner's samples). */
volatile LONG lx_dispatch_trace;static volatile LONG64 dispatch_address;
static __attribute__((noinline)) int dispatch_traced(uint64_t rip){if(!lx_dispatch_trace){const char*value=getenv("PSXRS_LIFT_DISPATCH_TRACE");
 if(value)InterlockedExchange64(&dispatch_address,(LONG64)strtoull(value,0,16));InterlockedExchange(&lx_dispatch_trace,value?2:1);}
 return lx_dispatch_trace==2&&(uint64_t)dispatch_address==rip;}
void lx_trace_dispatch(Cpu*c){if(lx_dispatch_trace==1||!dispatch_traced(c->rip))return;fprintf(stderr,"lift dispatch thread=%llu rip=%llx gpr=",(unsigned long long)current_thread_id(),(unsigned long long)c->rip);for(int i=0;i<16;i++)fprintf(stderr,"%s%llx",i?",":"",(unsigned long long)c->gpr[i]);fprintf(stderr," r6mem=%llx,%llx,%llx r3state=%llx,%llx\n",(unsigned long long)lx_load(c,c->gpr[6],8),(unsigned long long)lx_load(c,c->gpr[6]+8,8),(unsigned long long)lx_load(c,c->gpr[6]+16,8),(unsigned long long)lx_load(c,c->gpr[3]+0x40,8),(unsigned long long)lx_load(c,c->gpr[3]+0x50,8));fflush(stderr);}
"#;

#[cfg(test)]
#[path = "tests/runner_dispatch.rs"]
mod tests;

/// The guest window (W-ABI): `LX_GUEST_SIZE` bytes mapped from `lx_guest_base`, and the lifted
/// code's bound `LX_GUEST_SPAN`, both from the manifest (`runner::source` writes them and the
/// values); past the window the span is held reserved and inaccessible.
pub const GUEST_LINKED: &str = "#define LX_GUEST_AT ((void*)(uintptr_t)lx_guest_base)\n\
                                #define LX_GUEST_BOUND LX_GUEST_SPAN\n";
/// A probe compiled without `LX_GUEST_LINKED` reserves its window anywhere, and bounds by it.
pub const GUEST_PROBE: &str =
    "#define LX_GUEST_AT ((void*)0)\n#define LX_GUEST_BOUND LX_GUEST_SIZE\n";

/// The Windows runner's table of host imports its transport serves (`runner::source`).
#[cfg(windows)]
pub(super) fn write_hosts(out: &mut String, hosts: &[(&str, &str)]) {
    use std::fmt::Write;
    out.push_str("static const Host hosts[]={");
    for (library, nid) in hosts {
        let _ = write!(out, "{{\"{library}\",\"{nid}\"}},");
    }
    out.push_str("{0}};\n");
}

/// The guest data-page size committed for the exported data objects.
pub const LX_DATA_SIZE: u64 = 0x1000;
/// The offset of the "eboot.bin" program-name string inside the data page.
pub const LX_DATA_NAME: u64 = 0xf00;
