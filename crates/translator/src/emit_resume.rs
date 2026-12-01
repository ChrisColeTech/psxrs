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

/// The jump to the point `lx_return` enters the function at. Its registers and flags were just
/// loaded from `Cpu`, as at any entry.
pub fn entry(points: &BTreeSet<u64>) -> String {
    let cases = points
        .iter()
        .map(|point| format!("case 0x{point:x}ull:goto L_{point:x};"))
        .collect::<String>();
    format!(
        "if(__builtin_expect(c->resume_pc!=0,0)){{uint64_t p=c->resume_pc;c->resume_pc=0;\
         switch(p){{{cases}default:lx_unsupported(c,p,7);return;}}}}\n"
    )
}
