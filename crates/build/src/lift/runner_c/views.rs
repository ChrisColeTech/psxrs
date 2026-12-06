//! Guest memory as shared sections (docs/12 F3, docs/waves/AUDIT-EXEC.md): with the tracking block
//! mapped, the runner reserves the guest window as one placeholder, and every commit maps a new
//! pagefile section over the part of it that has no view yet. The block's mapped bitmap says
//! which pages have a view, and its log lists the views (address, size, section offset, section
//! handle) so the host can map the same sections in its own process. A decommit unmaps the
//! views, keeping the placeholder; the rest of a view that is only partly decommitted is mapped
//! again from the same section. A dead view's handle is closed once the host has seen it die.
//! The default since its check run (AUDIT-EXEC.md); `PSXRS_LIFT_VIEWS=off` (the image inherits
//! the host's environment), no block, or no placeholders keep one private reservation.
//! The placeholder covers the whole span the lifted code accepts (the PS5's 8.5 TiB, W-ABI),
//! so AMM memory past the 1 TiB window is mapped as views too (GTA6.md batch 5); the mapped
//! bitmap covers the window only, and past it the system says what has a view.

macro_rules! views {
    () => {
        r#"#define LX_VIEW_MAPPED 0x4201000ull
#define LX_VIEW_LOG 0x6201000ull
#define LX_VIEW_ENTRIES 0x40000ull
#define LX_VIEW_COUNT 16
#define LX_VIEW_GENERATION 24
#define LX_VIEW_SEEN 32
#define LX_VIEW_FLAG 40
#ifndef MEM_REPLACE_PLACEHOLDER
#define MEM_REPLACE_PLACEHOLDER 0x4000
#endif
#ifndef MEM_PRESERVE_PLACEHOLDER
#define MEM_PRESERVE_PLACEHOLDER 0x2
#endif
#ifndef MEM_RESERVE_PLACEHOLDER
#define MEM_RESERVE_PLACEHOLDER 0x40000
#endif
typedef struct{volatile LONG64 address,size,offset,handle,died,serial;}LxView;
typedef PVOID(WINAPI*LxAlloc2)(HANDLE,PVOID,SIZE_T,ULONG,ULONG,void*,ULONG);
typedef PVOID(WINAPI*LxMap3)(HANDLE,HANDLE,PVOID,ULONG64,SIZE_T,ULONG,ULONG,void*,ULONG);
typedef BOOL(WINAPI*LxUnmap2)(HANDLE,PVOID,ULONG);
static LxMap3 lx_map3;static LxUnmap2 lx_unmap2;static int lx_views;static SRWLOCK view_lock=SRWLOCK_INIT;
static HANDLE view_handles[LX_VIEW_ENTRIES];static uint64_t view_free[LX_VIEW_ENTRIES],view_frees,view_serial;
static LxView*view_log(void){return(LxView*)(lx_track+LX_VIEW_LOG);}
static volatile LONG64*view_word(uint64_t at){return(volatile LONG64*)(lx_track+at);}
/* The window as one placeholder; 0 when the block is not mapped or the system has none. */
static unsigned char*views_reserve(void){const char*off=getenv("PSXRS_LIFT_VIEWS");if(!lx_track||(off&&!strcmp(off,"off")))return 0;HMODULE k=GetModuleHandleA("kernelbase.dll");if(!k)return 0;
 LxAlloc2 alloc2=(LxAlloc2)(void*)GetProcAddress(k,"VirtualAlloc2");lx_map3=(LxMap3)(void*)GetProcAddress(k,"MapViewOfFile3");
 lx_unmap2=(LxUnmap2)(void*)GetProcAddress(k,"UnmapViewOfFile2");if(!alloc2||!lx_map3||!lx_unmap2)return 0;
 unsigned char*b=alloc2(0,LX_GUEST_AT,(SIZE_T)LX_GUEST_BOUND,MEM_RESERVE|MEM_RESERVE_PLACEHOLDER,PAGE_NOACCESS,0,0);lx_views=b!=0;
 if(lx_views)InterlockedExchange64(view_word(LX_VIEW_FLAG),1);return b;}
/* Closes the handles of views the host has seen die, and frees their entries. */
static void view_sweep(void){uint64_t seen=(uint64_t)*view_word(LX_VIEW_SEEN),n=(uint64_t)*view_word(LX_VIEW_COUNT);LxView*v=view_log();
 for(uint64_t i=0;i<n;i++)if(view_handles[i]&&!v[i].handle&&v[i].died&&(uint64_t)v[i].died<=seen){CloseHandle(view_handles[i]);view_handles[i]=0;view_free[view_frees++]=i;}}
static int view_add(uint64_t a,uint64_t size,uint64_t offset,HANDLE h){uint64_t n=(uint64_t)*view_word(LX_VIEW_COUNT),i;
 if(view_frees)i=view_free[--view_frees];else if(n<LX_VIEW_ENTRIES)i=n;else return 0;LxView*v=view_log()+i;
 v->address=(LONG64)a;v->size=(LONG64)size;v->offset=(LONG64)offset;v->died=0;v->serial=(LONG64)++view_serial;view_handles[i]=h;
 InterlockedExchange64(&v->handle,(LONG64)(uintptr_t)h);if(i==n)InterlockedExchange64(view_word(LX_VIEW_COUNT),(LONG64)(n+1));
 if(i==n&&!((n+1)&0x1fff)){char text[128];DWORD wrote;int k=snprintf(text,sizeof text,"lift image: view log at %llu of %llu entries\n",(unsigned long long)(n+1),(unsigned long long)LX_VIEW_ENTRIES);
  if(k>0)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)k,&wrote,0);}return 1;}
/* Why the last commit failed: the step and the system's error, for `view_report`. */
static const char*view_step="none";static DWORD view_error;
static int view_fail(const char*step){view_step=step;view_error=GetLastError();return 0;}
/* A failed commit, with the log's state: entries used, live views, dead ones whose handles wait
   for the host to see them die, and free entries. */
static void view_report(uint64_t a,uint64_t n){uint64_t count=(uint64_t)*view_word(LX_VIEW_COUNT),live=0,waiting=0;LxView*v=view_log();
 for(uint64_t i=0;i<count;i++){if(v[i].handle)live++;else if(view_handles[i])waiting++;}char text[320];DWORD wrote;
 int k=snprintf(text,sizeof text,"lift image: commit of %llx+%llx failed (%s, error %lu); view log %llu of %llu entries: %llu live, %llu dead awaiting the host (seen %lld of %lld), %llu free\n",
  (unsigned long long)a,(unsigned long long)n,view_step,(unsigned long)view_error,(unsigned long long)count,(unsigned long long)LX_VIEW_ENTRIES,(unsigned long long)live,(unsigned long long)waiting,
  (long long)*view_word(LX_VIEW_SEEN),(long long)*view_word(LX_VIEW_GENERATION),(unsigned long long)view_frees);if(k>0)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)k,&wrote,0);}
static void view_marks(uint64_t a,uint64_t e,int on){for(uint64_t q=a;q<e&&q<LX_GUEST_SIZE;q+=0x1000)track_set(LX_VIEW_MAPPED,q>>12,on);}
/* Where the run of pages from `q` that all have a view (or all have none) ends, before `e`;
   `*mapped` says which, -1 when the system cannot say. */
static uint64_t view_run(uint64_t q,uint64_t e,int*mapped){uint64_t r=q;if(q<LX_GUEST_SIZE){*mapped=track_bit(LX_VIEW_MAPPED,q>>12);
  while(r<e&&r<LX_GUEST_SIZE&&track_bit(LX_VIEW_MAPPED,r>>12)==*mapped)r+=0x1000;return r;}
 MEMORY_BASIC_INFORMATION m;if(!VirtualQuery(guest_base+q,&m,sizeof m)){*mapped=-1;return e;}*mapped=m.Type==MEM_MAPPED;
 r=(uint64_t)((unsigned char*)m.BaseAddress+m.RegionSize-guest_base);return r<e?r:e;}
/* Makes [a, a+n) one placeholder piece, splitting the one it starts in; 0 when that piece is
   shorter (the caller maps one piece at a time). Its length goes in `got`. */
static int view_hole(uint64_t a,uint64_t n,uint64_t*got){MEMORY_BASIC_INFORMATION m;
 if(!VirtualQuery(guest_base+a,&m,sizeof m)||m.State!=MEM_RESERVE)return 0;uint64_t end=(uint64_t)((unsigned char*)m.BaseAddress+m.RegionSize-guest_base);
 uint64_t piece=end-a<n?end-a:n;*got=piece;return((unsigned char*)m.AllocationBase==guest_base+a&&end==a+piece)||VirtualFree(guest_base+a,(SIZE_T)piece,MEM_RELEASE|MEM_PRESERVE_PLACEHOLDER);}
/* Maps new sections over [a, a+n), which has no view: one per placeholder piece it covers. */
static int view_map(uint64_t a,uint64_t n,DWORD protection){while(n){uint64_t piece;if(!view_hole(a,n,&piece))return view_fail("placeholder");
  HANDLE h=CreateFileMappingA(INVALID_HANDLE_VALUE,0,PAGE_EXECUTE_READWRITE|SEC_COMMIT,(DWORD)(piece>>32),(DWORD)piece,0);if(!h)return view_fail("section");
  if(!lx_map3(h,GetCurrentProcess(),guest_base+a,0,(SIZE_T)piece,MEM_REPLACE_PLACEHOLDER,protection,0,0)){view_fail("view");CloseHandle(h);return 0;}
  /* A full log: the view is taken out again, so nothing is mapped that the host can't see. */
  if(!view_add(a,piece,0,h)){view_fail("log full");lx_unmap2(GetCurrentProcess(),guest_base+a,MEM_PRESERVE_PLACEHOLDER);CloseHandle(h);return 0;}
  view_marks(a,a+piece,1);a+=piece;n-=piece;}return 1;}
/* Commits [a, a+n): new views where there are none, and `protection` where there are. */
static void*view_commit(uint64_t a,uint64_t n,DWORD protection){uint64_t p=a&~0xfffull,e=(a+n+0xfff)&~0xfffull;if(!n||e>LX_GUEST_BOUND||e<=p)return 0;
 AcquireSRWLockExclusive(&view_lock);view_sweep();int ok=1;for(uint64_t q=p;ok&&q<e;){int mapped;uint64_t r=view_run(q,e,&mapped);
  DWORD old;ok=mapped<0?view_fail("query"):mapped?VirtualProtect(guest_base+q,(SIZE_T)(r-q),protection,&old)!=0||view_fail("protect"):view_map(q,r-q,protection);q=r;}
 if(!ok)view_report(a,n);InterlockedIncrement64(view_word(LX_VIEW_GENERATION));ReleaseSRWLockExclusive(&view_lock);return ok?guest_base+a:0;}
/* Maps [a, a+size) again from offset `offset` of the section `h` (a copy of its handle), with
   the protections its pages had: `regions` pairs of (end, protection) from `a`. */
static int view_again(HANDLE h,uint64_t a,uint64_t size,uint64_t offset,const uint64_t*regions,size_t count){HANDLE d;
 uint64_t got;if(!view_hole(a,size,&got)||got!=size)return 0;
 if(!DuplicateHandle(GetCurrentProcess(),h,GetCurrentProcess(),&d,0,FALSE,DUPLICATE_SAME_ACCESS))return 0;
 if(!lx_map3(d,GetCurrentProcess(),guest_base+a,offset,(SIZE_T)size,MEM_REPLACE_PLACEHOLDER,PAGE_READWRITE,0,0)){CloseHandle(d);return 0;}
 if(!view_add(a,size,offset,d))return 0;uint64_t q=a;DWORD old;for(size_t i=0;i<count;i++){if(regions[2*i+1]!=PAGE_READWRITE)VirtualProtect(guest_base+q,(SIZE_T)(regions[2*i]-q),(DWORD)regions[2*i+1],&old);q=regions[2*i];}return 1;}
/* The protections of [a, e) as (end, protection) pairs; 0 when there are more than `room`. */
static size_t view_regions(uint64_t a,uint64_t e,uint64_t*out,size_t room){size_t n=0;while(a<e){MEMORY_BASIC_INFORMATION m;if(n==room||!VirtualQuery(guest_base+a,&m,sizeof m))return 0;
 uint64_t end=(uint64_t)((unsigned char*)m.BaseAddress+m.RegionSize-guest_base);if(end>e)end=e;out[2*n]=end;out[2*n+1]=m.Protect;n++;a=end;}return n;}
/* Unmaps every view in [a, a+n); the parts of a view outside it are mapped again. */
static int view_unmap(uint64_t a,uint64_t n){uint64_t p=a&~0xfffull,e=(a+n+0xfff)&~0xfffull;if(!n||e>LX_GUEST_BOUND||e<=p)return 0;
 AcquireSRWLockExclusive(&view_lock);int ok=1;LxView*v=view_log();uint64_t count=(uint64_t)*view_word(LX_VIEW_COUNT),left[64],right[64];
 for(uint64_t i=0;i<count;i++){if(!v[i].handle)continue;uint64_t s=(uint64_t)v[i].address,t=s+(uint64_t)v[i].size,off=(uint64_t)v[i].offset;if(t<=p||s>=e)continue;
  size_t nl=s<p?view_regions(s,p,left,32):0,nr=t>e?view_regions(e,t,right,32):0;if((s<p&&!nl)||(t>e&&!nr)){ok=0;continue;}
  if(!lx_unmap2(GetCurrentProcess(),guest_base+s,MEM_PRESERVE_PLACEHOLDER)){ok=0;continue;}
  InterlockedExchange64(&v[i].handle,0);v[i].died=*view_word(LX_VIEW_GENERATION)+1;view_marks(s<p?p:s,t>e?e:t,0);
  if(s<p)ok&=view_again(view_handles[i],s,p-s,off,left,nl);if(t>e)ok&=view_again(view_handles[i],e,t-e,off+(e-s),right,nr);}
 InterlockedIncrement64(view_word(LX_VIEW_GENERATION));ReleaseSRWLockExclusive(&view_lock);return ok;}
"#
    };
}
