//! A host hook at a guest instruction (a title's patch table, `build::lift::title_hooks`): the
//! registers are written to `Cpu`, the host's `lx_hook` runs with them, and they are read back;
//! when it answers 1 and the hook has a resume address, the guest continues there instead of at
//! the instruction. Flags are left as they are: a hook neither reads nor sets them.

use std::collections::{BTreeMap, BTreeSet};

use crate::DecodedFunction;

/// One hooked instruction: the id the host is called with, and where the guest continues when
/// the host answers 1 (`None`: at the instruction, whatever the answer).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hook {
    pub id: u32,
    pub resume: Option<u64>,
}

/// The resume addresses inside `function`, which become labels.
pub fn labels(function: &DecodedFunction, hooks: &BTreeMap<u64, Hook>) -> BTreeSet<u64> {
    hooks
        .range(function.start..function.end)
        .filter_map(|(_, hook)| hook.resume)
        .filter(|resume| function.start <= *resume && *resume < function.end)
        .collect()
}

/// The call before the instruction at `ip`, or nothing when it has no hook.
pub fn call(function: &DecodedFunction, hooks: &BTreeMap<u64, Hook>, ip: u64) -> String {
    let Some(hook) = hooks.get(&ip) else {
        return String::new();
    };
    let spill: String = (0..16)
        .map(|index| format!("c->gpr[{index}]=r{index};"))
        .collect();
    let fill: String = (0..16)
        .map(|index| format!("r{index}=c->gpr[{index}];"))
        .collect();
    let id = hook.id;
    match hook.resume {
        Some(resume) => format!(
            "{{{spill}int h=lx_hook(c,{id});{fill}if(c->halted)return;if(h){{{}}}}}\n",
            crate::emit_flow::jump(function, resume, ip)
        ),
        None => format!("{{{spill}lx_hook(c,{id});{fill}if(c->halted)return;}}\n"),
    }
}
