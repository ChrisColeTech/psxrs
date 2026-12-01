pub const HEADER: &str = r#"#include "psxrs_cpu.h"
#include <windows.h>
#include <process.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#define LX_SENTINEL 0x7ffeffffffffffffull
#define LX_KEY_NEXT 0xffffffffu
#define LX_GUEST_SIZE 0x4000000000ull
#define LX_TLS 0x200000000ull
#define LX_DATA 0x1f0000000ull
#define LX_STACK 0x300000000ull
#define LX_MAP 0x800000000ull
#define LX_PENDING 256
#define LX_THREADS 256
#define LX_TLS_STRIDE 0x1000000ull
#define LX_STACK_STRIDE 0x4000000ull
typedef struct{uint64_t slot,target;const char*nid;}Import;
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
typedef struct{uint64_t id,entry,arg,more[3],stack,result;int detached,done;HANDLE handle;}GuestThread;
static Pending pending[LX_PENDING];static GuestThread threads[LX_THREADS];
static CRITICAL_SECTION output_lock,thread_lock;static volatile LONG64 next_request=0,next_thread=1;
static volatile LONG lifecycle_fault;
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static DWORD context_slot=TLS_OUT_OF_INDEXES;
static PVOID exception_handler;
static ThreadContext*thread_context(void){return context_slot==TLS_OUT_OF_INDEXES?0:(ThreadContext*)TlsGetValue(context_slot);}
static uint64_t current_thread_id(void){ThreadContext*value=thread_context();return value?value->id:0;}
static void output(const char*format,...){va_list args;EnterCriticalSection(&output_lock);va_start(args,format);vprintf(format,args);va_end(args);fflush(stdout);LeaveCriticalSection(&output_lock);}
void lx_trace_instruction(Cpu*c,uint64_t rip,uint64_t flags,uint64_t r0,uint64_t r1,uint64_t r2,uint64_t r3,uint64_t r4,uint64_t r5,uint64_t r6,uint64_t r7){
 static volatile LONG64 count;static uint64_t start;static LONG ready;if(!ready){const char*value=getenv("PSXRS_LIFT_INSTRUCTION_TRACE");start=value?strtoull(value,0,16):UINT64_MAX;InterlockedExchange(&ready,1);}if(rip<start||rip>=start+0x1000)return;
 LONG64 n=InterlockedIncrement64(&count);if(n<=4096||(n%1000000)==0){uint64_t active=0,done=0;for(size_t i=2;i<LX_THREADS;i++){if(threads[i].handle)active|=1ull<<i;if(threads[i].done)done|=1ull<<i;}fprintf(stderr,"lift instruction n=%lld thread=%llu rip=%llx flags=%llx r0=%llx r1=%llx r2=%llx r3=%llx r4=%llx r5=%llx r6=%llx r7=%llx stack=%llx requests=%lld next-thread=%lld fault=%ld active=%llx done=%llx\n",(long long)n,(unsigned long long)current_thread_id(),(unsigned long long)rip,(unsigned long long)flags,(unsigned long long)r0,(unsigned long long)r1,(unsigned long long)r2,(unsigned long long)r3,(unsigned long long)r4,(unsigned long long)r5,(unsigned long long)r6,(unsigned long long)r7,(unsigned long long)lx_load(c,r4,8),(long long)next_request,(long long)next_thread,(long)lifecycle_fault,(unsigned long long)active,(unsigned long long)done);}}
void lx_trace_dispatch(Cpu*c){const char*value=getenv("PSXRS_LIFT_DISPATCH_TRACE");if(!value||strtoull(value,0,16)!=c->rip)return;fprintf(stderr,"lift dispatch thread=%llu rip=%llx gpr=",(unsigned long long)current_thread_id(),(unsigned long long)c->rip);for(int i=0;i<16;i++)fprintf(stderr,"%s%llx",i?",":"",(unsigned long long)c->gpr[i]);fprintf(stderr," r6mem=%llx,%llx,%llx r3state=%llx,%llx\n",(unsigned long long)lx_load(c,c->gpr[6],8),(unsigned long long)lx_load(c,c->gpr[6]+8,8),(unsigned long long)lx_load(c,c->gpr[6]+16,8),(unsigned long long)lx_load(c,c->gpr[3]+0x40,8),(unsigned long long)lx_load(c,c->gpr[3]+0x50,8));fflush(stderr);}
static LONG CALLBACK report_exception(EXCEPTION_POINTERS*info){ThreadContext*thread=thread_context();Cpu*c=thread?thread->cpu:0;uint64_t fault=info->ExceptionRecord->ExceptionInformation[1],guest=fault-(uint64_t)(uintptr_t)guest_base;fprintf(stderr,"lift host exception code=%lx instruction=%p access=%llu target=%llx %s=%llx thread=%llu rip=%llx source=%llx kind=%u\n",
 (unsigned long)info->ExceptionRecord->ExceptionCode,info->ExceptionRecord->ExceptionAddress,(unsigned long long)info->ExceptionRecord->ExceptionInformation[0],
 (unsigned long long)fault,guest<LX_GUEST_SIZE?"guest":"outside-guest",(unsigned long long)guest,(unsigned long long)(thread?thread->id:0),
 (unsigned long long)(c?c->rip:0),(unsigned long long)(c?c->dispatch_source:0),c?c->dispatch_kind:0);fflush(stderr);return EXCEPTION_CONTINUE_SEARCH;}
"#;

/// The guest data-page size committed for the exported data objects.
pub const LX_DATA_SIZE: u64 = 0x1000;
/// The offset of the "eboot.bin" program-name string inside the data page.
pub const LX_DATA_NAME: u64 = 0xf00;
