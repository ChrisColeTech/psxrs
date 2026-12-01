//! Where a guest call ends that did not return normally: after a `longjmp`, a throw, or any other
//! change of `rsp` and `rip` (W-LIFT7).
//!
//! Every pending guest call has a host frame, and knows its slot (the guest address its return
//! address was pushed to) and that return address. If the guest came back to both, the call
//! returned. If not, `rsp` says whose activation the guest is in now:
//! - At or below the slot, it is in the callee's. The guest goes on at `rip`, in place of the
//!   callee, and this call is still pending.
//! - Above it, this frame's function may also be dead. The frame returns, and the next older
//!   pending call decides. In the end one finds `rsp` at or below its own slot, and goes on there.
//!
//! So the function that the guest goes on in does not need its old host frame, and every register
//! comes from `Cpu`. `rip` must be a function's start or a listed point. Each stop has a name.

use std::fmt::Write as _;

/// Names for a stop, passed to the runner's `lx_lost`.
const RUNTIME: &str = r#"
enum { LX_LOST_PAST_HOST=8, LX_LOST_STACK=9, LX_LOST_PLACE=10 };
void lx_lost(const Cpu*c,uint64_t slot,uint64_t back,uint64_t site,uint32_t cls);
static void lx_stop(Cpu*c,uint64_t slot,uint64_t back,uint64_t site,uint32_t cls){
  lx_lost(c,slot,back,site,cls);lx_unsupported(c,c->rip,cls);}
static GuestFn lx_point(uint64_t at){size_t low=0,high=sizeof lx_points/sizeof *lx_points-1;
  while(low<high){size_t middle=(low+high)/2;if(lx_points[middle].at<at)low=middle+1;else high=middle;}
  return lx_points[low].at==at?lx_points[low].function:0;}
int lx_listed(uint64_t at){return lx_point(at)!=0;}
static int lx_on_stack(const Cpu*c,uint64_t a){return a>=c->stack_base&&a-c->stack_base<=c->stack_size;}
int lx_return(Cpu*c,uint64_t slot,uint64_t back,uint64_t site){for(;;){uint64_t rsp=c->gpr[4];
  if(c->halted)return 1;
  /* `ret 16` leaves rsp higher, but it took its return address from this slot. */
  if(c->rip==back&&(rsp==slot+8||(rsp>slot+8&&c->return_slot==slot))){c->return_slot=c->left_slot=0;return 0;}
  if(!c->left_slot){c->left_slot=slot;c->left_back=back;c->left_site=site;}
  if(!lx_on_stack(c,slot)||!lx_on_stack(c,rsp)){lx_stop(c,slot,back,site,LX_LOST_STACK);return 1;}
  if(rsp>slot)return 1;
  uint64_t left=c->left_slot;c->return_slot=c->left_slot=0;
  GuestFn f=lx_point(c->rip);c->dispatch_source=site;c->dispatch_kind=6;
  if(f){c->resume_pc=c->rip;f(c);}else lx_dispatch(c);
  /* Nothing has run since: the place itself was refused. */
  if(c->halted&&c->unsupported_class==6&&c->dispatch_kind==6&&!c->left_slot){
    c->left_slot=left;lx_stop(c,slot,back,site,LX_LOST_PLACE);return 1;}}}
/* The host's own call into the guest, so nothing older can go on. */
void lx_host_return(Cpu*c,uint64_t slot,uint64_t back){
  if((c->rip!=back||c->gpr[4]!=slot+8)&&lx_return(c,slot,back,0)&&!c->halted)
    lx_stop(c,slot,back,0,LX_LOST_PAST_HOST);}
"#;

/// The C of `lx_return` and the points it can continue at, each with its function (both sorted by
/// point). `#include "psxrs_cpu.h"` and the functions' declarations come before it.
pub fn emit_unwind(owners: &[(u64, u64)]) -> String {
    let mut out = String::from(
        "typedef struct LxPoint{uint64_t at;GuestFn function;}LxPoint;\nstatic const LxPoint lx_points[]={\n",
    );
    for (point, function) in owners {
        let _ = writeln!(out, "{{0x{point:x}ull,f_{function:x}}},");
    }
    // The last row is past every address, so a search always ends on a row.
    out.push_str("{UINT64_MAX,0}};");
    out + RUNTIME
}
