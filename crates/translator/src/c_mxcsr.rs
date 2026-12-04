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
#else
static inline void lx_mxcsr_load(Cpu*c){(void)c;}
static inline void lx_mxcsr_fold(Cpu*c){(void)c;}
static inline void lx_guest_call(Cpu*c,GuestFn f){f(c);}
#endif
"#;
