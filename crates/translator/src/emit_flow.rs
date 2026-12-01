use std::collections::BTreeSet;

use crate::{DecodedFunction, JumpTable};

pub fn direct_call(
    target: u64,
    ip: u64,
    next_ip: u64,
    starts: &BTreeSet<u64>,
    owner: u64,
    resumable: bool,
) -> String {
    let invoke = if starts.contains(&target) {
        format!("f_{target:x}(c)")
    } else {
        format!(
            "c->dispatch_source=0x{ip:x}ull;c->dispatch_kind=1;c->rip=0x{target:x}ull;lx_dispatch(c)"
        )
    };
    let resume = resume_check(owner, resumable);
    format!(
        "r4-=8;lx_store(c,r4,8,0x{next_ip:x}ull);{}{invoke};if(c->halted)return;{resume}{}",
        sync_state(target),
        reload_volatile()
    )
}

/// Leaves the function for the one at `c->rip` and never comes back, so it must give up its host
/// stack first: guest code jumps between functions round a loop any number of times. The compiler
/// makes it a jump or stops with an error (`LX_TAIL`, `c_header.rs`).
const TRANSFER: &str = "LX_TAIL return lx_dispatch(c);";

pub fn indirect_jump(
    function: &DecodedFunction,
    value: String,
    ip: u64,
    table: Option<&JumpTable>,
) -> String {
    let dispatch = format!(
        "{}c->dispatch_source=0x{ip:x}ull;c->dispatch_kind=3;c->rip={value};{TRANSFER}",
        sync_state(ip)
    );
    if let Some(table) = table {
        // Several entries often share a target (a switch's default); each case appears once.
        let targets: BTreeSet<u64> = table.targets.iter().copied().collect();
        let cases = targets
            .iter()
            .map(|target| format!("case 0x{target:x}ull:{}", jump(function, *target, ip)))
            .collect::<String>();
        // A value outside the proven table still goes where the guest sends it.
        return format!("switch({value}){{{cases}default:{{{dispatch}}}}}");
    }
    dispatch
}

pub fn indirect_call(value: String, ip: u64, next_ip: u64, owner: u64, resumable: bool) -> String {
    let resume = resume_check(owner, resumable);
    format!(
        "{{uint64_t t={value};r4-=8;lx_store(c,r4,8,0x{next_ip:x}ull);{}\
         c->dispatch_source=0x{ip:x}ull;c->dispatch_kind=2;c->rip=t;lx_dispatch(c);\
         if(c->halted)return;{resume}{}}}",
        sync_state(ip),
        reload_volatile()
    )
}

pub fn jump(function: &DecodedFunction, target: u64, source: u64) -> String {
    if function
        .instructions
        .iter()
        .any(|instruction| instruction.ip() == target)
    {
        format!("goto L_{target:x};")
    } else {
        format!(
            "{}c->dispatch_source=0x{source:x}ull;c->dispatch_kind=4;\
             c->rip=0x{target:x}ull;{TRANSFER}",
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

fn resume_check(owner: u64, resumable: bool) -> String {
    if resumable {
        format!("if(c->resume_owner){{if(c->resume_owner==0x{owner:x}ull)goto LX_RESUME;return;}}")
    } else {
        "if(c->resume_owner)return;".to_owned()
    }
}
