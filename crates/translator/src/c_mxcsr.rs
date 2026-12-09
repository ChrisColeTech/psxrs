/// The guest's MXCSR is in the hardware the whole time a thread runs guest code (LIFT-SPEED item
/// 3): the runner loads it on the way in and puts the host's back on the way out and around host
/// imports, so a lifted function neither saves nor restores it. `c->mxcsr` has the control bits
/// and the flags up to the last fold; the hardware has the flags raised since. The masks are
/// always set in the hardware, so an exception the guest unmasked never traps on the host.
/// `lx_guest_call` is the host's call into guest code as the runner's `enter_guest` makes it.
pub const MXCSR_HEADER: &str = r#"
#if defined(LX_NATIVE_X86)
static inline void lx_mxcsr_load(Cpu*c){_mm_setcsr((c->mxcsr|0x1f80u)&0xffffu);}
static inline void lx_mxcsr_fold(Cpu*c){c->mxcsr|=_mm_getcsr()&0x3fu;}
static inline void lx_guest_call(Cpu*c,GuestFn f){uint32_t host=_mm_getcsr();lx_mxcsr_load(c);f(c);
  lx_mxcsr_fold(c);_mm_setcsr(host);}
#elif defined(__aarch64__)
/* arm64: FPSR's cumulative flags (IOC, DZC, OFC, UFC, IXC: bits 0-4) are the hardware's, in
   MXCSR's order but packed; a load clears them, a fold adds them to MXCSR's (IE, ZE, OE, UE,
   PE). The rounding mode stays the host's; the vector lane sets the guest's around its own
   lanes (`lx_vec_fp`). Writing FPSR is slow, so a load with none raised writes nothing. */
static inline uint64_t lx_fpsr(void){uint64_t v;__asm__ volatile("mrs %0, fpsr":"=r"(v)::"memory");
  return v;}
static inline void lx_mxcsr_load(Cpu*c){(void)c;uint64_t v=lx_fpsr();
  if(v&0x1f)__asm__ volatile("msr fpsr, %0"::"r"(v&~(uint64_t)0x1f):"memory");}
static inline void lx_mxcsr_fold(Cpu*c){uint64_t v=lx_fpsr();
  c->mxcsr|=(uint32_t)((v&1)|(v&0x1e)<<1);}
static inline void lx_guest_call(Cpu*c,GuestFn f){lx_mxcsr_load(c);f(c);lx_mxcsr_fold(c);}
#else
static inline void lx_mxcsr_load(Cpu*c){(void)c;}
static inline void lx_mxcsr_fold(Cpu*c){(void)c;}
static inline void lx_guest_call(Cpu*c,GuestFn f){f(c);}
#endif
"#;
