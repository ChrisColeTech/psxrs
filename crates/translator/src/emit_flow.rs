use std::collections::BTreeSet;

use crate::{DecodedFunction, JumpTable};

pub fn direct_call(target: u64, next_ip: u64, starts: &BTreeSet<u64>) -> String {
    let invoke = if starts.contains(&target) {
        format!("f_{target:x}(c)")
    } else {
        format!("c->rip=0x{target:x}ull;lx_dispatch(c)")
    };
    format!(
        "r4-=8;lx_store(c,r4,8,0x{next_ip:x}ull);{}{invoke};{}",
        sync_state(target),
        reload_volatile()
    )
}

pub fn indirect(
    function: &DecodedFunction,
    value: String,
    ip: u64,
    table: Option<&JumpTable>,
) -> String {
    if let Some(table) = table {
        let cases = table
            .targets
            .iter()
            .map(|target| format!("case 0x{target:x}ull:{}", jump(function, *target)))
            .collect::<String>();
        return format!("switch({value}){{{cases}default:break;}}");
    }
    format!("{}c->rip={value};lx_dispatch(c);return;", sync_state(ip))
}

pub fn jump(function: &DecodedFunction, target: u64) -> String {
    if function.start <= target && target < function.end {
        format!("goto L_{target:x};")
    } else {
        format!(
            "{}c->rip=0x{target:x}ull;lx_dispatch(c);return;",
            sync_state(target)
        )
    }
}

pub fn sync_state(rip: u64) -> String {
    let stores = (0..16)
        .map(|index| format!("c->gpr[{index}]=r{index};"))
        .collect::<String>();
    format!("{stores}c->rflags=lx_materialize(&F);lx_mxcsr_leave(c,LX_MXCSR);c->rip=0x{rip:x}ull;")
}

fn reload_volatile() -> String {
    let loads = [0, 1, 2, 4, 6, 7, 8, 9, 10, 11]
        .into_iter()
        .map(|index| format!("r{index}=c->gpr[{index}];"))
        .collect::<String>();
    format!("{loads}if(LX_HAS_FP)LX_MXCSR=lx_mxcsr_enter(c);")
}
