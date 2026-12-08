//! The macOS single-process runner's C (docs/13 §3.3, Model 2). It is the analogue of the Windows
//! runner (`runner_c.rs` + `runner_image_c.rs` + `runner_transport_c.rs` + `runner_c/{fault,halt}.rs`)
//! for one address space: `mach_vm_map` reserves the guest window at its base, `mprotect` commits
//! and decommits 16 KiB pages, a `pthread` hosts each guest thread, and imports are handed to the
//! Rust player through one callback (`LxHost`) while the Rust player's guest calls and mappings are
//! resolved from the dylib's `lx_guest_*` symbols (there is no second process to talk to, so the
//! Windows pipes, slots and shared tracking block are gone). `single_process.rs` (lift_run) is the
//! Rust side of this boundary.

pub const HEADER: &str = r#"#include "psxrs_cpu.h"
#include <mach/mach.h>
#include <mach/mach_vm.h>
#include <pthread.h>
#include <signal.h>
#include <setjmp.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/mman.h>
#include <stdint.h>
#define LX_SENTINEL 0x7ffeffffffffffffull
#define LX_KEY_NEXT 0xffffffffull
#define LX_TLS 0x200000000ull
#define LX_DATA 0x1f0000000ull
#define LX_STACK 0x300000000ull
#define LX_MAP 0x800000000ull
#define LX_THREADS 256
#define LX_TLS_STRIDE 0x1000000ull
#define LX_STACK_STRIDE 0x4000000ull
#define LX_HOST_BASE 0x7fff000000000000ull
#define PAGE_READWRITE (PROT_READ|PROT_WRITE)
#ifndef VM_FLAGS_OVERWRITE
#define VM_FLAGS_OVERWRITE 0x4000
#endif
typedef struct{uint64_t slot,target;int64_t addend;const char*nid;}Import;
typedef struct{uint64_t id,image,file,memory,alignment;int64_t offset;}Tls;
typedef struct{const char*nid;unsigned off,len;const char*init;int name_pointer;}LxDatum;
static const char*modules[];static const Import imports[];static const Tls tls[];static const uint64_t tls_slots[];
static const LxDatum lx_data[];
static uint64_t host_data(const char*n);
static unsigned char*guest_base;
/* The C-ABI boundary to the Rust player (single_process.rs): imports up, guest calls down. */
typedef struct LxHost{
  int(*host_import)(uint32_t index,uint64_t thread,uint64_t caller,
    const uint64_t integers[6],const uint64_t vector_words[16],const uint64_t stack[4],
    uint64_t fs_base,uint64_t*value,int*integer);
}LxHost;
typedef struct LxGuestWindow{unsigned char*base;uint64_t size;uint64_t bound;}LxGuestWindow;
static const LxHost*lx_host;
static volatile int lifecycle_fault;
volatile long lx_dispatch_trace;
static volatile int64_t dispatch_address;
static pthread_mutex_t output_lock=PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t thread_lock=PTHREAD_MUTEX_INITIALIZER;
static pthread_key_t context_key;
static int context_ready;
static void output(const char*format,...){
 va_list args;pthread_mutex_lock(&output_lock);va_start(args,format);vprintf(format,args);
 va_end(args);fflush(stdout);pthread_mutex_unlock(&output_lock);}
/* The host's guest-memory access is guarded against a guest-window fault becoming a host crash
   (guest_access.rs calls these with the run's own faults as named errors). `lx_host_mem_*`:
   `lx_guest_read`/`lx_guest_write` are `psxrs_cpu.h`'s inline guest helpers. */
static _Thread_local sigjmp_buf access_guard;
static _Thread_local volatile int access_armed;
static _Thread_local volatile uint64_t access_fault;
int lx_host_mem_read(uint64_t address,void*dst,size_t n,uint64_t*fault){
 access_armed=1;access_fault=0;
 if(sigsetjmp(access_guard,1)){access_armed=0;if(fault)*fault=access_fault;return 0;}
 memcpy(dst,guest_base+address,n);access_armed=0;return 1;}
int lx_host_mem_write(uint64_t address,const void*src,size_t n,uint64_t*fault){
 access_armed=1;access_fault=0;
 if(sigsetjmp(access_guard,1)){access_armed=0;if(fault)*fault=access_fault;return 0;}
 memcpy(guest_base+address,src,n);access_armed=0;return 1;}
"#;

/// Guest memory: reservation, commit, decommit, protection, and the module/data/TLS loaders whose
/// only host call is `commit_guest` / `protect_pages`.
pub const IMAGE: &str = r#"/* The guest window, one fixed reservation at `lx_guest_base` (VM_FLAGS_FIXED fails instead of
   replacing). `mach_vm_map` with current protection NONE and max ALL reserves the span without
   touching pages; `mprotect` commits (read-write) and `mprotect(PROT_NONE)` decommits. A decommit
   zeroes first: the pages come back zero, never MADV_FREE (docs/13 §3.3). */
static unsigned char*vm_reserve(uint64_t at,uint64_t size){
 mach_vm_address_t address=at;kern_return_t result=mach_vm_map(mach_task_self(),&address,
  (mach_vm_size_t)size,0,VM_FLAGS_FIXED,MEMORY_OBJECT_NULL,0,FALSE,VM_PROT_NONE,VM_PROT_ALL,
  VM_INHERIT_NONE);
 if(result!=KERN_SUCCESS)fprintf(stderr,"lift: the guest window at %llx could not be reserved (error %d)\n",
  (unsigned long long)at,result);
 return result==KERN_SUCCESS?(unsigned char*)(uintptr_t)address:0;}
/* Commits [a, a+n) read-write, at 16 KiB granularity; 0 for a bad or overlapping range. The
   protection is the Windows signature's, unused here: a commit is always read-write. */
static void*commit_guest(uint64_t a,uint64_t n,unsigned protection){uint64_t p=a&~0x3fffull,e=(a+n+0x3fff)&~0x3fffull;
 (void)protection;if(!n||e>LX_GUEST_BOUND||e<=p)return 0;
 if(mprotect(guest_base+p,(size_t)(e-p),PROT_READ|PROT_WRITE))return 0;
 return guest_base+a;}
/* UNMAP: the pages come back zero and untracked at their next commit. */
static int decommit_guest(uint64_t a,uint64_t n){uint64_t p=a&~0x3fffull,e=(a+n+0x3fff)&~0x3fffull;
 if(!n||e>LX_GUEST_BOUND||e<=p)return 0;memset(guest_base+p,0,(size_t)(e-p));
 return!mprotect(guest_base+p,(size_t)(e-p),PROT_NONE);}
static int map_range(uint64_t a,uint64_t n){return!commit_guest(a,n,PAGE_READWRITE);}
/* Whether the 16 KiB page at `a` is committed: its region keeps read or write access. */
static int page_committed(uint64_t a){mach_vm_address_t address=(mach_vm_address_t)(uintptr_t)(guest_base+a);
 mach_vm_size_t size=0;vm_region_basic_info_data_64_t info;mach_msg_type_number_t count=VM_REGION_BASIC_INFO_COUNT_64;
 mach_port_t object=MACH_PORT_NULL;kern_return_t result=mach_vm_region(mach_task_self(),&address,&size,
  VM_REGION_BASIC_INFO_64,(vm_region_info_t)&info,&count,&object);
 return result==KERN_SUCCESS&&(info.protection&(VM_PROT_READ|VM_PROT_WRITE))!=0;}
/* Gives every committed page of [a, a+n) its access (1: read, 2: write) and skips the others. */
static int protect_pages(uint64_t a,uint64_t n,unsigned access){uint64_t end=a+n;if(end<a)return 0;
 if(end>LX_GUEST_BOUND)end=LX_GUEST_BOUND;int protection=access&2?PROT_READ|PROT_WRITE:access?PROT_READ:PROT_NONE;
 for(uint64_t p=a&~0x3fffull;p<end;p+=0x4000){if(!page_committed(p))continue;uint64_t q=p+0x4000>end?end:p+0x4000;
  if(mprotect(guest_base+p,(size_t)(q-p),protection))return 0;}
 return 1;}
static int any_committed(uint64_t a,uint64_t n){uint64_t end=a+n;if(end<a||end>LX_GUEST_BOUND)return 1;
 for(uint64_t p=a&~0x3fffull;p<end;p+=0x4000)if(page_committed(p))return 1;return 0;}
/* A module: `PSXNAT3` 28-byte header, count 32-byte segments (a, n, z data and r relocations). */
static int load_one(const char*path){FILE*f=fopen(path,"rb");if(!f){fprintf(stderr,"open %s\n",path);return 1;}
 unsigned char h[28];if(fread(h,1,28,f)!=28||memcmp(h,"PSXNAT3",7)){fprintf(stderr,"header %s\n",path);fclose(f);return 1;}
 uint32_t count=*(uint32_t*)(h+24);
 for(uint32_t i=0;i<count;i++){unsigned char s[32];if(fread(s,1,32,f)!=32){fprintf(stderr,"segment header %s\n",path);return 1;}
  uint64_t a=*(uint64_t*)s,n=*(uint64_t*)(s+8),z=*(uint64_t*)(s+16);uint32_t r=*(uint32_t*)(s+28);
  if(z>n||map_range(a,n)){fprintf(stderr,"map %s %llx %llx\n",path,(unsigned long long)a,(unsigned long long)n);return 1;}
  unsigned char*b=malloc((size_t)n);if(!b||fread(b,1,(size_t)n,f)!=(size_t)n){free(b);fprintf(stderr,"segment data %s\n",path);return 1;}
  memcpy(guest_base+a,b,(size_t)z);
  for(uint32_t j=0;j<r;j++){uint64_t q[2];if(fread(q,8,2,f)!=2||q[0]+q[1]>n){free(b);return 1;}memcpy(guest_base+a+q[0],b+q[0],(size_t)q[1]);}
  free(b);}fclose(f);return 0;}
static int load_modules(void){for(size_t i=0;modules[i];i++)if(load_one(modules[i]))return 1;return 0;}
/* A slot holds the symbol's address plus its relocation's addend. */
static int bind_imports(void){for(size_t i=0;imports[i].slot;i++){uint64_t t=imports[i].target;
 if(!t)t=host_data(imports[i].nid);if(!t)return 1;*(uint64_t*)(guest_base+imports[i].slot)=t+(uint64_t)imports[i].addend;}
 return 0;}
static int setup_tls(Cpu*c,uint64_t thread){uint64_t total=0,max=0;for(size_t i=0;tls[i].id;i++){
 uint64_t n=(uint64_t)(-tls[i].offset);if(n>total)total=n;if(tls[i].id>max)max=tls[i].id;}
 size_t dto=(size_t)((total+0x10f)&~15ull),size=dto+(size_t)(max+1)*8;
 uint64_t base=LX_TLS+(thread?thread-1:0)*LX_TLS_STRIDE;unsigned char*p=commit_guest(base,size,0);
 if(!p)return 1;memset(p,0,size);uint64_t*dtv=(uint64_t*)(p+dto);
 for(size_t i=0;tls[i].id;i++){unsigned char*d=p+total+tls[i].offset;memcpy(d,guest_base+tls[i].image,(size_t)tls[i].file);
  dtv[tls[i].id]=base+total+tls[i].offset;}unsigned char*tcb=p+total;uint64_t gtcb=base+total;
 *(uint64_t*)tcb=gtcb;*(uint64_t*)(tcb+8)=base+dto;*(uint64_t*)(tcb+0x10)=gtcb;
 *(uint64_t*)(tcb+0x28)=0x595e9fbd94fda766ull;if(thread<=1)for(size_t i=0;tls_slots[i];i++)
 *(uint64_t*)(guest_base+tls_slots[i])=gtcb;c->fs_base=gtcb;return 0;}
 /* Defined by the dispatch table (`functions.c`): a nonlocal transfer's return and a listed point. */
void lx_host_return(Cpu*c,uint64_t slot,uint64_t back);int lx_listed(uint64_t at);
/* The host's only way into the guest: at c->rip. The portable lane folds MXCSR in its helpers. */
static void enter_guest(Cpu*c,uint64_t slot,uint64_t back){lx_dispatch(c);lx_host_return(c,slot,back);}
static void run_at(Cpu*c,uint64_t a){uint64_t slot=c->gpr[4]-=8;lx_store(c,slot,8,LX_SENTINEL);c->rip=a;
 enter_guest(c,slot,LX_SENTINEL);}
"#;

/// Guest threads on pthreads, the guest-call and mapping symbols the Rust player resolves, imports
/// through `LxHost`, the trace/dynamic-dispatch/lost helpers, and `lx_guest_prepare` + `lx_runner_run`.
pub const TRANSPORT: &str = r#"typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static ThreadContext*thread_context(void){return context_ready?pthread_getspecific(context_key):0;}
static uint64_t current_thread_id(void){ThreadContext*value=thread_context();return value?value->id:0;}
/* G43: once the run is ending, a guest thread other than main runs no further. */
static void lx_park(void){pthread_exit(0);}
static void lx_ending(Cpu*c){__atomic_store_n(&lifecycle_fault,1,__ATOMIC_SEQ_CST);c->halted=1;
 if(current_thread_id()!=1)lx_park();}
/* Where a nonlocal transfer could not go on (c_unwind.rs), on stderr in one write. */
void lx_lost(const Cpu*c,uint64_t slot,uint64_t back,uint64_t site,uint32_t cls){
 const char*why=cls==8?"past the host code that called the guest":cls==9?"to or from another stack":
  cls==10?"to a place that cannot be entered":"for an unknown reason";
 char text[512];int n=snprintf(text,sizeof text,"lift transfer stopped %s: thread=%llu class=%u rip=%llx rsp=%llx; left call=%llx slot=%llx return=%llx; stopped at call=%llx slot=%llx return=%llx\n",
  why,(unsigned long long)current_thread_id(),cls,(unsigned long long)c->rip,(unsigned long long)c->gpr[4],
  (unsigned long long)c->left_site,(unsigned long long)c->left_slot,(unsigned long long)c->left_back,
  (unsigned long long)site,(unsigned long long)slot,(unsigned long long)back);
 fflush(stderr);if(n>0)write(2,text,(size_t)n);}
static int dispatch_traced(uint64_t rip){if(!lx_dispatch_trace){const char*v=getenv("PSXRS_LIFT_DISPATCH_TRACE");
 if(v)__atomic_store_n(&dispatch_address,(int64_t)strtoull(v,0,16),__ATOMIC_SEQ_CST);
 __atomic_store_n(&lx_dispatch_trace,v?2:1,__ATOMIC_SEQ_CST);}
 return lx_dispatch_trace==2&&(uint64_t)__atomic_load_n(&dispatch_address,__ATOMIC_SEQ_CST)==rip;}
void lx_trace_dispatch(Cpu*c){if(lx_dispatch_trace==1||!dispatch_traced(c->rip))return;
 fprintf(stderr,"lift dispatch thread=%llu rip=%llx gpr=",(unsigned long long)current_thread_id(),(unsigned long long)c->rip);
 for(int i=0;i<16;i++)fprintf(stderr,"%s%llx",i?",":"",(unsigned long long)c->gpr[i]);fprintf(stderr,"\n");fflush(stderr);}
void lx_trace_instruction(Cpu*c,uint64_t rip,uint64_t flags,uint64_t r0,uint64_t r1,uint64_t r2,
 uint64_t r3,uint64_t r4,uint64_t r5,uint64_t r6,uint64_t r7){(void)c;
 fprintf(stderr,"lift instruction thread=%llu rip=%llx flags=%llx r0=%llx r1=%llx r2=%llx r3=%llx r4=%llx r5=%llx r6=%llx r7=%llx\n",
  (unsigned long long)current_thread_id(),(unsigned long long)rip,(unsigned long long)flags,(unsigned long long)r0,
  (unsigned long long)r1,(unsigned long long)r2,(unsigned long long)r3,(unsigned long long)r4,(unsigned long long)r5,
  (unsigned long long)r6,(unsigned long long)r7);fflush(stderr);}
void lx_dynamic_dispatch(Cpu*c){unsigned char*p=guest_base+c->rip;if(p[0]==0xff&&p[1]==0x25){int32_t d;
 memcpy(&d,p+2,4);c->dispatch_kind=5;c->rip=lx_load(c,c->rip+6+d,8);LX_TAIL return lx_dispatch(c);}
 if(lx_listed(c->rip))return;
 if(getenv("PSXRS_LIFT_DYNAMIC_TRACE"))fprintf(stderr,"lift dynamic unsupported thread=%llu target=%llx source=%llx kind=%u rsp=%llx return=%llx\n",
  (unsigned long long)current_thread_id(),(unsigned long long)c->rip,(unsigned long long)c->dispatch_source,
  c->dispatch_kind,(unsigned long long)c->gpr[4],(unsigned long long)lx_load(c,c->gpr[4],8));
 lx_unsupported(c,c->rip,6);}
/* One import: the fast house calls are not here (a later wave); every NID goes to the host. */
void lx_host_import(Cpu*c,uint32_t x){uint64_t integers[6]={c->gpr[7],c->gpr[6],c->gpr[2],c->gpr[1],c->gpr[8],c->gpr[9]};
 uint64_t vector_words[16]={0},stack[4]={0},value,thread=current_thread_id();
 for(int i=0;i<8;i++)memcpy(vector_words+2*i,c->ymm[i].bytes,16);
 uint64_t rsp=c->gpr[4],caller=lx_load(c,rsp,8),slot=rsp+8;for(int i=0;i<4;i++){if(!lx_range(c,slot+(uint64_t)i*8,8))return;stack[i]=lx_load(c,slot+(uint64_t)i*8,8);}
 if(lifecycle_fault){lx_ending(c);return;}
 int integer=0;if(lx_host->host_import(x,thread,caller,integers,vector_words,stack,c->fs_base,&value,&integer)){lx_ending(c);return;}
 if(integer)c->gpr[0]=value;else memcpy(c->ymm[0].bytes,&value,8);lx_import_return(c);}
/* Guest threads, one per pthread. Ids are reused round-robin from 2; main is 1. */
typedef struct{uint64_t id,entry,arg,more[3],stack,result;int halted,detached,done,live;pthread_t pthread;Cpu*cpu;}GuestThread;
static GuestThread threads[LX_THREADS];static volatile int64_t thread_exit_hook,next_thread=1;
static uint64_t thread_cursor=1;
static uint64_t claim_thread(void){uint64_t id=0;for(uint64_t n=0;n<LX_THREADS-2;n++){
 uint64_t at=2+(thread_cursor+n)%(LX_THREADS-2);
 if(!__atomic_load_n(&threads[at].live,__ATOMIC_ACQUIRE)){thread_cursor=at-1;__atomic_store_n(&threads[at].live,1,__ATOMIC_RELEASE);id=at;break;}}
 return id;}
static void free_thread(GuestThread*t){memset(t,0,sizeof(*t));}
static void report_thread(const char*what,uint64_t id,Cpu*c);
static void*cpu_create(uint64_t thread);static void cpu_start(Cpu*c);
static void run_key_destructors(Cpu*c,uint64_t out);
static void*guest_start(void*value){GuestThread*t=value;Cpu*c=cpu_create(t->id);if(!c)return 0;
 ThreadContext context={t->id,c};pthread_setspecific(context_key,&context);
 uint64_t slot=t->id-1,base=LX_STACK+slot*LX_STACK_STRIDE;
 if(!commit_guest(base,t->stack,0)||setup_tls(c,t->id)){free(c);return 0;}
 c->memory_base=(uint64_t)(uintptr_t)guest_base;c->memory_size=LX_GUEST_BOUND;c->stack_base=base;c->stack_size=t->stack;
 c->gpr[4]=base+t->stack-16;c->gpr[7]=t->arg;c->gpr[6]=t->more[0];c->gpr[2]=t->more[1];c->gpr[1]=t->more[2];
 t->cpu=c;run_at(c,t->entry);t->result=c->gpr[0];t->halted=c->halted!=0;
 if(c->halted&&!__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE))report_thread("halted",t->id,c);
 if(__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE))lx_park();
 uint64_t hook=(uint64_t)__atomic_load_n(&thread_exit_hook,__ATOMIC_ACQUIRE);if(hook&&!c->halted){
  c->gpr[7]=0;c->gpr[6]=0;c->gpr[2]=0;run_at(c,hook);}
 run_key_destructors(c,base);pthread_mutex_lock(&thread_lock);t->done=1;t->cpu=0;pthread_mutex_unlock(&thread_lock);
 if(t->detached){pthread_mutex_lock(&thread_lock);free_thread(t);pthread_mutex_unlock(&thread_lock);}
 free(c);return 0;}
uint64_t lx_guest_spawn(uint64_t entry,uint64_t arg,const uint64_t*more,uint64_t stack,
 int detached,uint64_t*thread){if(!entry||stack<0x4000)return 0;uint64_t id=claim_thread();if(!id)return 0;
 GuestThread*t=&threads[id];memset(t,0,sizeof(*t));t->id=id;t->entry=entry;t->arg=arg;t->stack=stack;
 t->detached=detached;if(more)memcpy(t->more,more,sizeof(t->more));
 __atomic_add_fetch(&next_thread,1,__ATOMIC_SEQ_CST);
 pthread_attr_t attr;pthread_attr_init(&attr);if(detached)pthread_attr_setdetachstate(&attr,PTHREAD_CREATE_DETACHED);
 int result=pthread_create(&t->pthread,&attr,guest_start,t);pthread_attr_destroy(&attr);
 if(result){pthread_mutex_lock(&thread_lock);free_thread(t);pthread_mutex_unlock(&thread_lock);return 0;}
 *thread=id;return 1;}
int lx_guest_join(uint64_t id,uint64_t*result,int*halted){if(id>=LX_THREADS||id==current_thread_id())return 0;
 pthread_t pthread;pthread_mutex_lock(&thread_lock);GuestThread*t=&threads[id];pthread=t->pthread;
 int joinable=t->pthread&&!t->detached;pthread_mutex_unlock(&thread_lock);if(!joinable)return 0;
 if(pthread_join(pthread,0))return 0;pthread_mutex_lock(&thread_lock);*result=t->result;
 if(halted)*halted=t->halted;free_thread(t);pthread_mutex_unlock(&thread_lock);return 1;}
int lx_guest_detach(uint64_t id){if(id>=LX_THREADS)return 0;pthread_mutex_lock(&thread_lock);
 GuestThread*t=&threads[id];if(!t->pthread||t->detached){pthread_mutex_unlock(&thread_lock);return 0;}
 t->detached=1;pthread_detach(t->pthread);if(t->done)free_thread(t);pthread_mutex_unlock(&thread_lock);return 1;}
void lx_guest_set_exit_hook(uint64_t entry){__atomic_store_n(&thread_exit_hook,(int64_t)entry,__ATOMIC_SEQ_CST);}
/* `scePthreadExit` ends the calling guest thread: it never returns to its import. */
void lx_guest_exit(void){ThreadContext*v=thread_context();if(v&&v->cpu)v->cpu->halted=1;pthread_exit(0);}
int lx_guest_call_function(uint64_t entry,const uint64_t arguments[4],uint64_t*value){
 ThreadContext*v=thread_context();if(!v||!v->cpu||!entry)return 0;Cpu*c=v->cpu;Cpu saved;memcpy(&saved,c,sizeof(Cpu));
 c->gpr[4]=(c->gpr[4]-128)&~15ull;c->gpr[7]=arguments[0];c->gpr[6]=arguments[1];c->gpr[2]=arguments[2];
 c->gpr[1]=arguments[3];run_at(c,entry);*value=c->gpr[0];if(c->halted)return 0;memcpy(c,&saved,sizeof(Cpu));return 1;}
static int64_t map_next=(int64_t)LX_MAP;
static uint64_t map_place(uint64_t hint,uint64_t size,uint64_t align){
 if(align<0x4000||(align&(align-1)))align=0x4000;size=(size+0x3fffull)&~0x3fffull;
 if(hint>=LX_GUEST_SIZE)return hint+size>hint&&hint+size<=LX_GUEST_BOUND?hint:0;
 for(;;){int64_t next=__atomic_load_n(&map_next,__ATOMIC_SEQ_CST);uint64_t base=hint?hint:(uint64_t)(next+align-1)&~(align-1),end=base+size;
  if(end<base||end>LX_GUEST_SIZE)return 0;uint64_t want=end>(uint64_t)next&&base>=LX_MAP?end:(uint64_t)next;
  if(want==(uint64_t)next||__atomic_compare_exchange_n(&map_next,&next,(int64_t)want,0,__ATOMIC_SEQ_CST,__ATOMIC_SEQ_CST))return base;}}
uint64_t lx_guest_map(uint64_t hint,uint64_t size,uint64_t align){uint64_t a=map_place(hint,size,align);
 return a&&commit_guest(a,size,0)?a:0;}
uint64_t lx_guest_reserve(uint64_t hint,uint64_t size,uint64_t align,int check){
 if(check&&any_committed(hint,size))return 0;return map_place(hint,size,align);}
int lx_guest_unmap(uint64_t a,uint64_t n){return n&&a+n>=a&&a+n<=LX_GUEST_BOUND&&decommit_guest(a,n);}
int lx_guest_protect(uint64_t a,uint64_t n,unsigned access){return protect_pages(a,n,access);}
int lx_guest_query(uint64_t a,uint64_t n){uint64_t end=a+n;if(!n||end<a||end>LX_GUEST_BOUND)return 0;
 for(uint64_t p=a&~0x3fffull;p<end;p+=0x4000)if(!page_committed(p))return 0;return 1;}
"#;

/// The signal handler (fault and write-tracking guard) and a thread-halt report.
pub const FAULT: &str = r#"static void report_thread(const char*what,uint64_t id,Cpu*c){char text[2048];const char*names[]=
 {"rax","rcx","rdx","rbx","rsp","rbp","rsi","rdi","r8","r9","r10","r11","r12","r13","r14","r15"};size_t n=0;
 n+=(size_t)snprintf(text+n,sizeof(text)-n,"lift thread %s thread=%llu address=%llx class=%u rip=%llx source=%llx kind=%u\n",
  what,(unsigned long long)id,(unsigned long long)c->unsupported_address,c->unsupported_class,(unsigned long long)c->rip,
  (unsigned long long)c->dispatch_source,c->dispatch_kind);
 for(int i=0;i<16;i++)n+=(size_t)snprintf(text+n,sizeof(text)-n," %s=%llx",names[i],(unsigned long long)c->gpr[i]);
 n+=(size_t)snprintf(text+n,sizeof(text)-n,"\n");fflush(stderr);write(2,text,n);}
/* A guest window fault while the host is in `lx_guest_read/write` is the host's named error; any
   other guest-window fault is a genuine guest fault, named and then re-raised (docs/13 §3.3 item 5:
   the lifted code bounds-checks every access, so this is a safety net, not a normal path). */
static void guest_signal(int sig,siginfo_t*info,void*context){(void)sig;(void)context;
 uint64_t addr=(uint64_t)(uintptr_t)info->si_addr;
 uint64_t guest=guest_base?addr-(uint64_t)(uintptr_t)guest_base:1;
 if(access_armed&&guest_base&&guest<LX_GUEST_BOUND){access_fault=addr;access_armed=0;siglongjmp(access_guard,1);}
 static const char message[]="lift: guest fault outside a guarded access\n";write(2,message,sizeof(message)-1);
 signal(SIGBUS,SIG_DFL);signal(SIGSEGV,SIG_DFL);raise(sig);}
static void install_signals(void){struct sigaction action;memset(&action,0,sizeof(action));
 action.sa_sigaction=guest_signal;action.sa_flags=SA_SIGINFO;sigemptyset(&action.sa_mask);
 sigaction(SIGBUS,&action,0);sigaction(SIGSEGV,&action,0);}
"#;

/// `cpu_start`/`cpu_create` (aligned, portable: no x86 `fldcw`), key destructors, and the two
/// entry points `lx_guest_prepare` and `lx_runner_run`.
pub const MAIN: &str = r#"static void cpu_start(Cpu*c){memset(c,0,sizeof(Cpu));c->mxcsr=0x9fc0;c->x87.control=0x37f;c->x87.tag=0xffff;}
/* posix_memalign: calloc promises 16 bytes, the compiler issues 32-byte moves on Cpu.ymm. */
static void*cpu_create(uint64_t thread){(void)thread;Cpu*c=0;
 if(posix_memalign((void**)&c,_Alignof(Cpu),sizeof(Cpu)))return 0;
 if((uintptr_t)c%_Alignof(Cpu)){fprintf(stderr,"lift thread misaligned cpu=%p\n",(void*)c);exit(9);}
 cpu_start(c);return c;}
/* Each finishing thread asks the runtime for its key destructors (LX_KEY_NEXT), as on Windows. */
static void run_key_destructors(Cpu*c,uint64_t out){
 while(!c->halted&&!__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE)){
  uint64_t integers[6]={out,0,0,0,0,0},vectors[16]={0},stack[4]={0},value=0;int integer=0;
  if(lx_host->host_import((uint32_t)LX_KEY_NEXT,current_thread_id(),0,integers,vectors,stack,c->fs_base,&value,&integer)){lx_ending(c);return;}
  if(!value)return;uint64_t destructor=lx_load(c,out,8);c->gpr[7]=lx_load(c,out+8,8);run_at(c,destructor);}}
int lx_guest_prepare(LxGuestWindow*window){
 if(!window){return 1;}
 guest_base=vm_reserve((uint64_t)(uintptr_t)LX_GUEST_AT,LX_GUEST_BOUND);
 if(!guest_base)return 2;
 window->base=guest_base;window->size=LX_GUEST_SIZE;window->bound=LX_GUEST_BOUND;
 if(pthread_key_create(&context_key,0))return 3;
 context_ready=1;install_signals();return 0;}
int lx_runner_run(const LxHost*host){
 if(!guest_base||!host)return 2;lx_host=host;
 if(load_modules())return 3;if(bind_imports())return 4;
 Cpu c;cpu_start(&c);
 if(setup_tls(&c,1))return 6;if(!commit_guest(LX_STACK,@STACK@,0))return 7;
 c.memory_base=(uint64_t)(uintptr_t)guest_base;c.memory_size=LX_GUEST_BOUND;c.stack_base=LX_STACK;
 ThreadContext main_context={1,&c};pthread_setspecific(context_key,&main_context);
 threads[1].id=1;threads[1].cpu=&c;threads[1].live=1;c.stack_size=@STACK@;c.gpr[4]=c.stack_base+c.stack_size-16;
 int continuing=getenv("PSXRS_X5_CONTINUE")!=0;c.boundary_address=continuing?0:0x@BOUNDARY@ull;
 c.boundary_callsite=continuing?0:0x@CALLSITE@ull;
 for(size_t i=0;inits[i];i++){c.gpr[7]=0;c.gpr[6]=0;c.gpr[2]=0;run_at(&c,inits[i]);}
 uint64_t params=LX_STACK+0x100;memcpy(guest_base+params,"eboot.bin",10);uint64_t argv[4]={@ARGC@,params,0,0};
 memcpy(guest_base+params+0x20,argv,sizeof(argv));c.gpr[7]=params+0x20;c.gpr[6]=LX_SENTINEL;c.rip=0x@ENTRY@ull;
 uint64_t top=c.gpr[4],back=lx_load(&c,top,8);enter_guest(&c,top,back);
 __atomic_store_n(&lifecycle_fault,1,__ATOMIC_SEQ_CST);
 output("DONE %u %u %llx %llx %llx %u %llx %llx %u\n",c.halted,c.boundary_hit,
  (unsigned long long)c.boundary_address,(unsigned long long)c.boundary_callsite,
  (unsigned long long)c.unsupported_address,c.unsupported_class,(unsigned long long)c.rip,
  (unsigned long long)c.dispatch_source,c.dispatch_kind);
 if(c.halted==1&&c.unsupported_address&&c.unsupported_address<LX_GUEST_SIZE){fprintf(stderr,
  "demand target=%llx source=%llx kind=%u caller=%llx rax=%llx bytes=",
  (unsigned long long)c.unsupported_address,(unsigned long long)c.dispatch_source,c.dispatch_kind,
  (unsigned long long)lx_load(&c,c.gpr[4],8),(unsigned long long)c.gpr[0]);
  for(int i=0;i<16;i++)fprintf(stderr,"%02x",guest_base[c.unsupported_address+i]);fputc('\n',stderr);}
 return c.boundary_address?(c.boundary_hit?0:1):(c.halted?1:0);}
"#;
