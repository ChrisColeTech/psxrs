#[cfg(windows)]
#[path = "runner_c/track.rs"]
#[macro_use]
mod track;
#[cfg(windows)]
#[path = "runner_c/views.rs"]
#[macro_use]
mod views;

#[cfg(windows)]
pub const IMAGE: &str = concat!(
    track!(),
    views!(),
    r#"/* With a write watch, so that lift-run can ask which pages were written since it last looked
   (NtGetWriteWatch on its handle, READS.md (g)); with the tracking block too when the host names
   one (runner_c/track.rs), and as shared sections when asked (runner_c/views.rs). The rest of the
   lifted code's span past the window is held reserved and inaccessible until AMM commits there
   (W-ABI; views reserve the whole span as their placeholder). */
static int reserve_guest(void){if(track_open())return 1;guest_base=views_reserve();
 if(!guest_base)guest_base=VirtualAlloc(LX_GUEST_AT,LX_GUEST_SIZE,MEM_RESERVE|MEM_WRITE_WATCH,PAGE_NOACCESS);
 if(!guest_base)fprintf(stderr,"lift: the guest window at %p could not be reserved (error %lu)\n",LX_GUEST_AT,GetLastError());
 if(guest_base&&!lx_views&&LX_GUEST_BOUND>LX_GUEST_SIZE&&!VirtualAlloc(guest_base+LX_GUEST_SIZE,(SIZE_T)(LX_GUEST_BOUND-LX_GUEST_SIZE),MEM_RESERVE,PAGE_NOACCESS)){
  fprintf(stderr,"lift: the guest span past the window could not be reserved (error %lu)\n",GetLastError());return 1;}
 return!guest_base;}
static void*commit_guest(uint64_t a,uint64_t n,DWORD protection){track_hold(a,n,1);track_mark(a,n,0);
 void*r=lx_views?view_commit(a,n,protection):VirtualAlloc(guest_base+a,(size_t)n,MEM_COMMIT,protection);
 if(r)track_mark(a,n,track_plain(protection));track_hold(a,n,0);return r;}
/* UNMAP: the pages come back zero and untracked at their next commit. */
static int decommit_guest(uint64_t a,uint64_t n){track_hold(a,n,1);track_mark(a,n,0);
 int ok=lx_views?view_unmap(a,n):VirtualFree(guest_base+a,(size_t)n,MEM_DECOMMIT)!=0;track_hold(a,n,0);return ok;}
static void set_root(void){char p[MAX_PATH];DWORD n=GetModuleFileNameA(0,p,MAX_PATH);while(n&&p[n]!='\\')n--;
 if(n){p[n]=0;SetCurrentDirectoryA(p);}}
static int map_range(uint64_t a,uint64_t n){uint64_t p=a&~0xfffull,e=(a+n+0xfff)&~0xfffull;
 return!commit_guest(p,e-p,PAGE_EXECUTE_READWRITE);}
static int load_one(const char*path){FILE*f=fopen(path,"rb");if(!f){fprintf(stderr,"open %s\n",path);return 1;}unsigned char h[28];
 if(fread(h,1,28,f)!=28||memcmp(h,"PSXNAT3",7)){fprintf(stderr,"header %s\n",path);fclose(f);return 1;}uint32_t count=*(uint32_t*)(h+24);
 for(uint32_t i=0;i<count;i++){unsigned char s[32];if(fread(s,1,32,f)!=32){fprintf(stderr,"segment header %s\n",path);return 1;}
  uint64_t a=*(uint64_t*)s,n=*(uint64_t*)(s+8),z=*(uint64_t*)(s+16);uint32_t r=*(uint32_t*)(s+28);if(z>n||map_range(a,n)){fprintf(stderr,"map %s %llx %llx\n",path,(unsigned long long)a,(unsigned long long)n);return 1;}
  unsigned char*b=malloc((size_t)n);if(!b||fread(b,1,(size_t)n,f)!=(size_t)n){free(b);fprintf(stderr,"segment data %s\n",path);return 1;}memcpy(guest_base+a,b,(size_t)z);
  for(uint32_t j=0;j<r;j++){uint64_t q[2];if(fread(q,8,2,f)!=2||q[0]+q[1]>n){free(b);return 1;}memcpy(guest_base+a+q[0],b+q[0],(size_t)q[1]);}free(b);}fclose(f);return 0;}
static int load_modules(void){for(size_t i=0;modules[i];i++)if(load_one(modules[i]))return 1;return 0;}
/* A slot holds the symbol's address plus its relocation's addend: a class's vptr is its vtable
   symbol + 0x10 (dropping it sent every virtual call through such a pointer two slots low). */
static int bind_imports(void){for(size_t i=0;imports[i].slot;i++){uint64_t t=imports[i].target;
 if(!t)t=host_data(imports[i].nid);if(!t)return 1;*(uint64_t*)(guest_base+imports[i].slot)=t+(uint64_t)imports[i].addend;}return 0;}
static int setup_tls(Cpu*c,uint64_t thread){uint64_t total=0,max=0;for(size_t i=0;tls[i].id;i++){
 uint64_t n=(uint64_t)(-tls[i].offset);if(n>total)total=n;if(tls[i].id>max)max=tls[i].id;}
 size_t dto=(size_t)((total+0x10f)&~15ull),size=dto+(size_t)(max+1)*8;
 uint64_t base=LX_TLS+(thread?thread-1:0)*LX_TLS_STRIDE;unsigned char*p=commit_guest(base,size,PAGE_READWRITE);if(!p)return 1;
 /* A reused thread id must not see the last thread's `.tbss` or dtv. */
 memset(p,0,size);uint64_t*dtv=(uint64_t*)(p+dto);
 for(size_t i=0;tls[i].id;i++){unsigned char*d=p+total+tls[i].offset;memcpy(d,guest_base+tls[i].image,(size_t)tls[i].file);
 dtv[tls[i].id]=base+total+tls[i].offset;}unsigned char*tcb=p+total;uint64_t gtcb=base+total;
 *(uint64_t*)tcb=gtcb;*(uint64_t*)(tcb+8)=base+dto;*(uint64_t*)(tcb+0x10)=gtcb;
 *(uint64_t*)(tcb+0x28)=0x595e9fbd94fda766ull;if(thread<=1)for(size_t i=0;tls_slots[i];i++)
 *(uint64_t*)(guest_base+tls_slots[i])=gtcb;c->fs_base=gtcb;return 0;}
/* The host's only way into the guest, at `c->rip`. The guest's MXCSR is loaded for all the guest
   code that runs from here, and the caller's is put back on every way out (`lx_mxcsr_load` in
   psxrs_cpu.h). Host imports put the caller's back for their own time (`host_csr`). */
static __thread uint32_t host_csr=0x1f80;
static void enter_guest(Cpu*c,uint64_t slot,uint64_t back){uint32_t host=_mm_getcsr(),outer=host_csr;
  host_csr=host;lx_mxcsr_load(c);lx_dispatch(c);lx_host_return(c,slot,back);lx_mxcsr_fold(c);
  host_csr=outer;_mm_setcsr(host);}
static void run_at(Cpu*c,uint64_t a){uint64_t slot=c->gpr[4]-=8;lx_store(c,slot,8,LX_SENTINEL);c->rip=a;
  enter_guest(c,slot,LX_SENTINEL);}
void lx_dynamic_dispatch(Cpu*c){unsigned char*p=guest_base+c->rip;if(p[0]==0xff&&p[1]==0x25){int32_t d;
  memcpy(&d,p+2,4);c->dispatch_kind=5;c->rip=lx_load(c,c->rip+6+d,8);LX_TAIL return lx_dispatch(c);}if(lx_listed(c->rip))return; /* a jump to a listed point: the pending call goes on there */
 if(getenv("PSXRS_LIFT_DYNAMIC_TRACE"))fprintf(stderr,"lift dynamic unsupported thread=%llu target=%llx source=%llx kind=%u rsp=%llx return=%llx\n",(unsigned long long)current_thread_id(),(unsigned long long)c->rip,(unsigned long long)c->dispatch_source,c->dispatch_kind,(unsigned long long)c->gpr[4],(unsigned long long)lx_load(c,c->gpr[4],8));lx_unsupported(c,c->rip,6);}
"#
);

/// The data-page initialization and lookup, emitted after the `lx_data` table: one writable
/// guest object per row, the "eboot.bin" name string, and `__progname`'s pointer to it.
pub const HOST_DATA: &str = r#"static int lx_data_ready;
static void lx_data_init(void){if(!commit_guest(LX_DATA,LX_DATA_SIZE,PAGE_READWRITE))return;
 for(size_t i=0;lx_data[i].nid;i++){unsigned char*p=guest_base+LX_DATA+lx_data[i].off;
  if(lx_data[i].init)memcpy(p,lx_data[i].init,lx_data[i].len);
  if(lx_data[i].name_pointer)*(uint64_t*)p=LX_DATA+LX_DATA_NAME;}
 memcpy(guest_base+LX_DATA+LX_DATA_NAME,"eboot.bin",10);lx_data_ready=1;}
static uint64_t host_data(const char*n){if(!lx_data_ready)lx_data_init();if(!lx_data_ready)return 0;
 for(size_t i=0;lx_data[i].nid;i++)if(!strcmp(n,lx_data[i].nid))return LX_DATA+lx_data[i].off;return 0;}
"#;
