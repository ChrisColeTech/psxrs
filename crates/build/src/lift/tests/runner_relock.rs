//! A guest that ignores EDEADLK and unlocks twice, then really does unlock too often.
//! Exercise the Windows image's actual import path and stderr, not a model of it.
use super::{Runner, import, probing};

const GUEST: &str = r#"#include "psxrs_cpu.h"
static uint64_t call(Cpu*c,unsigned x,uint64_t site){
 c->gpr[4]-=8;lx_store(c,c->gpr[4],8,site);c->gpr[7]=0x100080;lx_host_import(c,x);
 return c->gpr[0];}
void lx_dispatch(Cpu*c){
 uint64_t top=c->gpr[4];c->gpr[4]-=0x100;
 lx_store(c,0x100080,8,0x100100);
 lx_store(c,0x100168,8,0x505358524d545821ull^0x100100);
 lx_store(c,0x100170,4,1);
 if(call(c,0,0x400010)!=0||call(c,0,0x400020)!=0x8002000bull||
    call(c,1,0x400030)!=0||call(c,1,0x400040)!=0x80020001ull||
    call(c,1,0x400050)!=0x80020001ull){c->halted=1;return;}
 /* A later successful acquisition must not inherit the old relock. */
 if(call(c,0,0x400060)!=0||call(c,0,0x400070)!=0x8002000bull||
    call(c,1,0x400080)!=0||call(c,0,0x400090)!=0||
    call(c,1,0x4000a0)!=0||call(c,1,0x4000b0)!=0x80020001ull){c->halted=1;return;}
 c->gpr[4]=top;lx_import_return(c);}
"#;

#[test]
fn f6_distinguishes_a_leftover_unlock_from_a_lost_owner() {
    if !probing() {
        return;
    }
    let mut manifest = super::super::super::manifest(&[]);
    manifest.imports = serde_json::from_value(serde_json::json!([
        import("libkernel", "9UK1vLZQft4", 0x10_0000),
        import("libkernel", "tn3VlD0hG60", 0x10_0008),
    ]))
    .expect("imports");
    let source = super::super::super::source(&manifest, 0x40_0000).expect("source");
    let source = source.replace(
        "if(load_modules())return 3;",
        "if(!commit_guest(0x100000,0x1000,PAGE_READWRITE))return 3;",
    );
    let mut runner = Runner::start_source("f6-relock", &source, GUEST, &[]);
    assert!(runner.line().starts_with("DONE 0 "), "{}", runner.errors());
    assert_eq!(runner.exit_code(), Some(0));
    let log = runner.errors();
    assert_eq!(log.matches("mutex unlock refused").count(), 2, "{log}");
    assert!(log.contains("EDEADLK at 400020"), "{log}");
    assert!(log.contains("EPERM at 400040"), "{log}");
    assert!(log.contains("caller 400050"), "{log}");
    assert!(log.contains("caller 4000b0"), "{log}");
}
