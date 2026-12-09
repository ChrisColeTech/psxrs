//! The macOS single-process runner's C (docs/13 §3.3, Model 2). It is the analogue of the Windows
//! runner (`runner_c.rs` + `runner_image_c.rs` + `runner_transport_c.rs` + `runner_c/{fault,halt}.rs`)
//! for one address space: `mach_vm_map` reserves the guest window at its base, `mprotect` commits
//! and decommits 16 KiB pages, a `pthread` hosts each guest thread, and imports are handed to the
//! Rust player through one callback (`LxHost`) while the Rust player's guest calls and mappings are
//! resolved from the dylib's `lx_guest_*` symbols (there is no second process to talk to, so the
//! Windows pipes, slots and shared tracking block are gone). `single_process.rs` (lift_run) is the
//! Rust side of this boundary. Threads and calls are `transport`, the counter and cpuid `cpu`, the
//! fault guard and the entry points `entry`.

mod cpu;
mod entry;
mod transport;

pub use cpu::CPU;
pub use entry::{FAULT, MAIN};
pub use transport::TRANSPORT;

pub const HEADER: &str = r#"#include "psxrs_cpu.h"
#include <dlfcn.h>
#include <limits.h>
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
  int(*resolve_gfx)(uint64_t address,uint32_t size,int write);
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
 memcpy(guest_base+address,src,n);access_armed=0;
 /* A host write of a tagged pointer (`PSXRS_DIAG_TAG`, the guest store's sibling). */
 static uint64_t tag;static int ready;
 if(!ready){const char*t=getenv("PSXRS_DIAG_TAG");tag=t?strtoull(t,0,16):0;ready=1;}
 if(tag)for(size_t at=0;at+8<=n;at+=8){uint64_t v;memcpy(&v,(const unsigned char*)src+at,8);
  if((v>>40)==(tag>>40))fprintf(stderr,"lift host tag write at=%llx value=%llx bytes=%zu\n",
   (unsigned long long)(address+at),(unsigned long long)v,n);}
 return 1;}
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
/* The module table's paths are the package's; the player's working folder is not the package
   (Windows ran the runner in it), so a relative one is found beside this image (dladdr). */
static int load_modules(void){Dl_info self;char folder[PATH_MAX],path[PATH_MAX];
 if(!dladdr((const void*)load_modules,&self)||!self.dli_fname){fprintf(stderr,"lift: the image's own path is unknown\n");return 1;}
 snprintf(folder,sizeof folder,"%s",self.dli_fname);char*slash=strrchr(folder,'/');if(slash)*slash=0;else strcpy(folder,".");
 for(size_t i=0;modules[i];i++){const char*m=modules[i];
  if(m[0]!='/'){snprintf(path,sizeof path,"%s/%s",folder,m);m=path;}if(load_one(m))return 1;}
 return 0;}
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
/* The host's only way into the guest: at c->rip. FPSR's flags are the guest's here (c_mxcsr). */
static void enter_guest(Cpu*c,uint64_t slot,uint64_t back){lx_mxcsr_load(c);lx_dispatch(c);
 lx_host_return(c,slot,back);lx_mxcsr_fold(c);}
static void run_at(Cpu*c,uint64_t a){uint64_t slot=c->gpr[4]-=8;lx_store(c,slot,8,LX_SENTINEL);c->rip=a;
 enter_guest(c,slot,LX_SENTINEL);}
"#;
