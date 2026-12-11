//! The runner's side of push-model write tracking (`constants/track.rs`, docs/waves/AUDIT-EXEC.md
//! F2): it maps the block the host names in `PSXRS_LIFT_MEMORY`, and a vectored handler, first in
//! the chain, takes a write to an armed page: under the page's stripe lock it makes the page
//! writable and disarms it, and the write goes on. A write to a page that is not plain (the guest
//! made it read-only, or it is not committed) goes on down the chain as before. Every commit,
//! decommit and protection change of guest memory runs with the range's stripes held and leaves
//! its pages disarmed, plain only when committed read-write. Without the variable none of this
//! runs and the write watch answers alone. A macro, so that its text can come before the image's
//! memory functions, which call it.

macro_rules! track {
    () => {
        r#"#define LX_TRACK_READY 0x4b43525458535850ull
#define LX_TRACK_LOCKS 0x1000ull
#define LX_TRACK_STRIPE 0x200ull
#define LX_TRACK_ARMED 0x201000ull
#define LX_TRACK_PLAIN 0x2201000ull
#define LX_TRACK_CLEAN 0x6e01000ull
#define LX_TRACK_BYTES 0x6e11000ull
static unsigned char*lx_track;
static volatile LONG*track_lock_word(uint64_t s){return(volatile LONG*)(lx_track+LX_TRACK_LOCKS)+s;}
static void track_lock(uint64_t s){volatile LONG*l=track_lock_word(s);while(InterlockedCompareExchange(l,1,0))YieldProcessor();}
static void track_unlock(uint64_t s){InterlockedExchange(track_lock_word(s),0);}
static int track_bit(uint64_t map,uint64_t p){return(int)((((volatile LONG64*)(lx_track+map))[p>>6]>>(p&63))&1);}
static void track_set(uint64_t map,uint64_t p,int on){volatile LONG64*w=(volatile LONG64*)(lx_track+map)+(p>>6);LONG64 m=(LONG64)(1ull<<(p&63));
 if(on)InterlockedOr64(w,m);else InterlockedAnd64(w,~m);}
/* The stripe summary: stripe s is no longer clean, before a page of it is disarmed or made
   writable (the host sets it again only when it finds every page of the stripe armed). */
static void track_dirty(uint64_t s){InterlockedAnd64((volatile LONG64*)(lx_track+LX_TRACK_CLEAN)+(s>>6),~(LONG64)(1ull<<(s&63)));}
/* A plain page that is not armed may still fault once: another thread disarmed it after this
   write faulted. It is written again when the page allows it now. */
static LONG CALLBACK track_fault(EXCEPTION_POINTERS*info){EXCEPTION_RECORD*r=info->ExceptionRecord;
 if(r->ExceptionCode!=EXCEPTION_ACCESS_VIOLATION||r->NumberParameters<2||r->ExceptionInformation[0]!=1)return EXCEPTION_CONTINUE_SEARCH;
 uint64_t a=(uint64_t)r->ExceptionInformation[1]-(uint64_t)(uintptr_t)guest_base;if(a>=LX_GUEST_SIZE)return EXCEPTION_CONTINUE_SEARCH;
 uint64_t p=a>>12,s=p/LX_TRACK_STRIPE;int again=0;DWORD old;MEMORY_BASIC_INFORMATION m;track_lock(s);
 if(track_bit(LX_TRACK_ARMED,p)){track_dirty(s);again=VirtualProtect(guest_base+(p<<12),0x1000,PAGE_READWRITE,&old)!=0;if(again){track_set(LX_TRACK_ARMED,p,0);InterlockedIncrement64((volatile LONG64*)(lx_track+8));}}
 else if(track_bit(LX_TRACK_PLAIN,p)&&VirtualQuery(guest_base+(p<<12),&m,sizeof m))again=m.State==MEM_COMMIT&&(m.Protect==PAGE_READWRITE||m.Protect==PAGE_EXECUTE_READWRITE);
 track_unlock(s);return again?EXCEPTION_CONTINUE_EXECUTION:EXCEPTION_CONTINUE_SEARCH;}
/* 0 without the variable or with the block mapped and the handler in place; 1 when it fails. */
static int track_open(void){const char*name=getenv("PSXRS_LIFT_MEMORY");if(!name)return 0;HANDLE h=OpenFileMappingA(FILE_MAP_ALL_ACCESS,FALSE,name);if(!h)return 1;
 unsigned char*view=MapViewOfFile(h,FILE_MAP_ALL_ACCESS,0,0,(SIZE_T)LX_TRACK_BYTES);if(!view)return 1;lx_track=view;
 if(!AddVectoredExceptionHandler(1,track_fault))return 1;InterlockedExchange64((volatile LONG64*)lx_track,(LONG64)LX_TRACK_READY);return 0;}
/* Holds (on) or releases the stripes of [a, a+n), in order; nothing without the block. */
static void track_hold(uint64_t a,uint64_t n,int on){if(!lx_track||!n||a>=LX_GUEST_SIZE)return;uint64_t e=a+n>LX_GUEST_SIZE||a+n<a?LX_GUEST_SIZE:a+n;
 uint64_t first=(a>>12)/LX_TRACK_STRIPE,last=((e-1)>>12)/LX_TRACK_STRIPE;for(uint64_t s=first;s<=last;s++){if(on)track_lock(s);else track_unlock(s);}}
/* Disarms the pages of [a, a+n) and says whether they are plain; the stripes are held. */
static void track_mark(uint64_t a,uint64_t n,int plain){if(!lx_track||!n||a>=LX_GUEST_SIZE)return;uint64_t e=a+n>LX_GUEST_SIZE||a+n<a?LX_GUEST_SIZE:a+n;
 for(uint64_t s=(a>>12)/LX_TRACK_STRIPE;s<=((e-1)>>12)/LX_TRACK_STRIPE;s++)track_dirty(s);
 for(uint64_t p=a>>12;p<=(e-1)>>12;p++){track_set(LX_TRACK_ARMED,p,0);track_set(LX_TRACK_PLAIN,p,plain);}}
static int track_plain(DWORD protection){return protection==PAGE_READWRITE||protection==PAGE_EXECUTE_READWRITE;}
"#
    };
}
