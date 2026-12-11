//! The host's guarded copies in and out of the guest window (`lx_host_mem_read`/`_write`),
//! emitted right after the runner's `HEADER`, which declares `guest_base`.

/// A guest-window fault during one of these copies is the copy's named error, not a crash.
pub const HOST_ACCESS: &str = r#"
/* The host's guest-memory access is guarded against a guest-window fault becoming a host crash
   (guest_access.rs calls these with the run's own faults as named errors). `lx_host_mem_*`:
   `lx_guest_read`/`lx_guest_write` are `psxrs_cpu.h`'s inline guest helpers. */
static _Thread_local sigjmp_buf access_guard;
static _Thread_local volatile int access_armed;
static _Thread_local volatile uint64_t access_fault;
/* The mask is not saved: on macOS that is a `sigprocmask` and a `sigaltstack` call per access,
   a fifth of the GPU command thread at First Light's pier. The handler (no SA_NODEFER, no
   SA_ONSTACK) leaves only the faulting signal blocked, which the fault path unblocks. */
static int access_faulted(uint64_t*fault){sigset_t faults;sigemptyset(&faults);
 sigaddset(&faults,SIGBUS);sigaddset(&faults,SIGSEGV);pthread_sigmask(SIG_UNBLOCK,&faults,0);
 access_armed=0;if(fault)*fault=access_fault;return 0;}
int lx_host_mem_read(uint64_t address,void*dst,size_t n,uint64_t*fault){
 access_armed=1;access_fault=0;
 if(sigsetjmp(access_guard,0))return access_faulted(fault);
 memcpy(dst,guest_base+address,n);access_armed=0;return 1;}
int lx_host_mem_write(uint64_t address,const void*src,size_t n,uint64_t*fault){
 access_armed=1;access_fault=0;
 if(sigsetjmp(access_guard,0))return access_faulted(fault);
 memcpy(guest_base+address,src,n);access_armed=0;
 /* A host write of a tagged pointer (`PSXRS_DIAG_TAG`, the guest store's sibling). */
 static uint64_t tag;static int ready;
 if(!ready){const char*t=getenv("PSXRS_DIAG_TAG");tag=t?strtoull(t,0,16):0;ready=1;}
 if(tag)for(size_t at=0;at+8<=n;at+=8){uint64_t v;memcpy(&v,(const unsigned char*)src+at,8);
  if((v>>40)==(tag>>40))fprintf(stderr,"lift host tag write at=%llx value=%llx bytes=%zu\n",
   (unsigned long long)(address+at),(unsigned long long)v,n);}
 return 1;}
"#;
