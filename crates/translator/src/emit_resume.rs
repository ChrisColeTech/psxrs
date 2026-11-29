use std::collections::BTreeSet;

use crate::DecodedFunction;

pub fn labels(function: &DecodedFunction) -> BTreeSet<u64> {
    let mut labels = BTreeSet::new();
    for instruction in &function.instructions {
        let target = instruction.near_branch_target();
        if function.start <= target && target < function.end {
            labels.insert(target);
        }
    }
    labels
}

pub fn entry(function: &DecodedFunction) -> String {
    let cases = function
        .instructions
        .iter()
        .map(|instruction| {
            format!(
                "case 0x{:x}ull:goto L_{:x};",
                instruction.ip(),
                instruction.ip()
            )
        })
        .collect::<String>();
    let loads = (0..16)
        .map(|index| format!("r{index}=c->gpr[{index}];"))
        .collect::<String>();
    format!(
        "LX_RESUME:if(c->resume_owner){{if(c->resume_owner!=0x{:x}ull)return;{loads}\
         F=(LazyFlags){{.old=c->rflags,.width=64,.defined=0}};uint64_t p=c->resume_pc;\
         c->resume_owner=0;c->resume_pc=0;switch(p){{{cases}\
         default:lx_unsupported(c,p,7);return;}}}}\n",
        function.start
    )
}

pub fn publish(rip: u64) -> String {
    let stores = (0..16)
        .map(|index| format!("c->gpr[{index}]=r{index};"))
        .collect::<String>();
    format!("{stores}c->rflags=lx_materialize(&F);c->rip=0x{rip:x}ull;\n")
}
