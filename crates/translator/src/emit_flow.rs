use std::collections::BTreeSet;

use crate::{DecodedFunction, JumpTable};

/// What a call needs to know: the functions it can call directly, and whether it publishes the
/// flags (`flag_live.rs`).
pub struct Flow<'a> {
    pub starts: &'a BTreeSet<u64>,
    /// Calls and returns leave the flags as they are (SysV): `c->rflags` keeps its other bits.
    pub abi: bool,
}

pub fn direct_call(target: u64, ip: u64, next_ip: u64, flow: &Flow) -> String {
    let invoke = if flow.starts.contains(&target) {
        format!("f_{target:x}(c)")
    } else {
        format!(
            "c->dispatch_source=0x{ip:x}ull;c->dispatch_kind=1;c->rip=0x{target:x}ull;lx_dispatch(c)"
        )
    };
    format!(
        "r4-=8;lx_store(c,r4,8,0x{next_ip:x}ull);{}{invoke};if(c->halted)return;{}{}",
        call_state(target, flow.abi),
        return_check(ip, next_ip),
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

pub fn indirect_call(value: String, ip: u64, next_ip: u64, abi: bool) -> String {
    format!(
        "{{uint64_t t={value};r4-=8;lx_store(c,r4,8,0x{next_ip:x}ull);{}\
         c->dispatch_source=0x{ip:x}ull;c->dispatch_kind=2;c->rip=t;lx_dispatch(c);\
         if(c->halted)return;{}{}}}",
        call_state(ip, abi),
        return_check(ip, next_ip),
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
    call_state(rip, false)
}

/// The state a call or return publishes. Under the ABI the status flags have no role there, so
/// they are not worked out: `F.old` still has the direction flag and the rest.
pub fn call_state(rip: u64, abi: bool) -> String {
    let stores = (0..16)
        .map(|index| format!("c->gpr[{index}]=r{index};"))
        .collect::<String>();
    let flags = if abi {
        "c->rflags=F.old|2;"
    } else {
        "c->rflags=lx_materialize(&F);"
    };
    format!("{stores}{flags}c->rip=0x{rip:x}ull;")
}

fn reload_volatile() -> String {
    [0, 1, 2, 4, 6, 7, 8, 9, 10, 11]
        .into_iter()
        .map(|index| format!("r{index}=c->gpr[{index}];"))
        .collect()
}

/// The call returned only if the guest is at its return address with `rsp` just above the slot
/// that held it, which is still in `r4`. If not, `lx_return` decides (`c_unwind.rs`). The address
/// alone is not enough: a landing pad can be just after a call, in an older frame.
fn return_check(ip: u64, next_ip: u64) -> String {
    format!(
        "if(__builtin_expect((c->rip!=0x{next_ip:x}ull)|(c->gpr[4]!=r4+8),0)&&\
         lx_return(c,r4,0x{next_ip:x}ull,0x{ip:x}ull))return;"
    )
}
