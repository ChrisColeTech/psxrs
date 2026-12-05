//! Where a guest mapping goes and what access its pages have (`MAP`, `PROTECT`). A macro, so that
//! its text can be part of the one transport constant, before `service_request`, which calls it.

macro_rules! mappings {
    () => {
        r#"static volatile LONG64 map_next=(LONG64)LX_MAP;
/* A mapping without an address gets the next free range of the map area (LX_MAP up to the end
   of the guest window), aligned; a mapping at an address moves the free pointer past it. 0 when
   full. Past the window (the AMM window, in the span) only a mapping at its address is placed,
   and the free pointer stays. */
static uint64_t map_place(uint64_t hint,uint64_t size,uint64_t align){if(align<0x4000||(align&(align-1)))align=0x4000;
 size=(size+0x3fffull)&~0x3fffull;if(hint>=LX_GUEST_SIZE)return hint+size>hint&&hint+size<=LX_GUEST_BOUND?hint:0;for(;;){uint64_t next=(uint64_t)map_next,base=hint?hint:(next+align-1)&~(align-1),end=base+size;
  if(end<base||end>LX_GUEST_SIZE)return 0;uint64_t want=end>next&&base>=LX_MAP?end:next;
  if(want==next||InterlockedCompareExchange64(&map_next,(LONG64)want,(LONG64)next)==(LONG64)next)return base;}}
/* Whether a page of [a, a+n) is committed; a range outside the guest span counts as taken. */
static int any_committed(uint64_t a,uint64_t n){uint64_t end=a+n;MEMORY_BASIC_INFORMATION m;if(end<a||end>LX_GUEST_BOUND)return 1;
 while(a<end){if(!VirtualQuery(guest_base+a,&m,sizeof m)||m.State==MEM_COMMIT)return 1;a=(uint64_t)((unsigned char*)m.BaseAddress+m.RegionSize-guest_base);}return 0;}
/* Gives every committed page of a range its access (1: read, 2: write) and skips the others. Never
   an executable protection: WriteProcessMemory writes through PAGE_EXECUTE_READ, not PAGE_READONLY. */
static int protect_pages(uint64_t a,uint64_t n,unsigned access){DWORD old,protection=access&2?PAGE_READWRITE:access?PAGE_READONLY:PAGE_NOACCESS;
 uint64_t end=a+n;MEMORY_BASIC_INFORMATION m;if(end<a)return 0;if(end>LX_GUEST_BOUND)end=LX_GUEST_BOUND;
 while(a<end){if(!VirtualQuery(guest_base+a,&m,sizeof m))return 0;uint64_t next=(uint64_t)((unsigned char*)m.BaseAddress+m.RegionSize-guest_base);if(next>end)next=end;
  if(m.State==MEM_COMMIT&&!VirtualProtect(guest_base+a,(size_t)(next-a),protection,&old))return 0;a=next;}return 1;}
/* With the range's tracking stripes held: disarmed, and plain again only when made writable. */
static int protect_guest(uint64_t a,uint64_t n,unsigned access){track_hold(a,n,1);track_mark(a,n,0);int ok=protect_pages(a,n,access);
 if(ok&&(access&2))track_mark(a,n,1);track_hold(a,n,0);return ok;}
"#
    };
}
