//! Code that leaves a function other than by returning: throws, and the `setjmp`, context and
//! fiber functions a module imports, with what can reach them by direct calls and jumps.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;

use iced_x86::Instruction;
use loader::model::{ElfImage, LiftModule};

use crate::program::{Code, Next};

#[rustfmt::skip]
const IMPORTS: [(&str, &str); 14] = [
    ("vkuuLfhnSZI", "__cxa_throw"), ("ZL9FV4mJXxo", "__cxa_rethrow"),
    ("f1zwJ3jAI2k", "_Unwind_Resume"),
    ("gNQ1V2vfXDE", "setjmp"), ("sjpkrhugvVI", "_setjmp"), ("aRo9AhFUXcM", "sigsetjmp"),
    ("lKEN2IebgJ0", "longjmp"), ("+F+9hhi6k9Q", "_longjmp"), ("pebqbE5ws8s", "siglongjmp"),
    ("EXH1U-UBywI", "swapcontext"), ("2VRU7xiqLO8", "setcontext"),
    ("a0LLrZWac0M", "sceFiberRun"), ("PFT2S-tJ7Uk", "sceFiberSwitch"),
    ("hVYD7Ou2pCQ", "_sceFiberInitializeImpl"),
];

/// Every instruction that `starts` reach. Indirect calls, and indirect jumps without a proven
/// table, are not followed, so a place missing here can still be reached.
fn reached(code: &Code, starts: impl IntoIterator<Item = u64>) -> HashSet<u64> {
    let mut seen = HashSet::new();
    let mut pending: Vec<u64> = starts.into_iter().collect();
    while let Some(mut ip) = pending.pop() {
        while seen.insert(ip) {
            let Some(at) = code.index(ip) else { break };
            let i = &code.instructions[at];
            match code.next(i) {
                Next::Jump(to) => {
                    ip = to;
                    continue;
                }
                Next::Either(to) => pending.push(to),
                Next::Table(targets) => {
                    pending.extend(targets);
                    break;
                }
                Next::Call(target) => {
                    pending.extend(target);
                    if !code.returns_from(i, target) {
                        break;
                    }
                }
                Next::Fall => {}
                Next::Return | Next::Indirect(_) | Next::Stop => break,
            }
            ip = i.next_ip();
        }
    }
    seen
}

/// For each import: its call sites, and how many the initializers and the entry reach.
pub fn report(code: &Code, module: &LiftModule, image: &ElfImage, data: &[u8]) -> String {
    let mut initializers: BTreeSet<u64> = image.dynamic.init_roots.iter().copied().collect();
    initializers.extend(loader::analysis::roots::legacy_init_roots(image, data));
    let from_initializers = reached(code, initializers.iter().copied());
    let from_entry = reached(code, [module.entry]);
    let tables = image.fdes.iter().filter(|fde| fde.lsda.is_some()).count();
    let mut text = format!(
        "  functions with catch or cleanup tables={tables}; direct reach: initializers={} \
         ({} instructions), entry {:x} ({} instructions)\n",
        initializers.len(),
        from_initializers.len(),
        module.entry,
        from_entry.len()
    );
    for (slot, nid) in &code.imports {
        let Some((_, name)) = IMPORTS.iter().find(|(known, _)| known == nid) else {
            continue;
        };
        let reads =
            |i: &&Instruction| i.is_ip_rel_memory_operand() && i.ip_rel_memory_address() == *slot;
        let readers: Vec<&Instruction> = code.instructions.iter().filter(reads).collect();
        let stubs = readers.iter().filter(|i| i.is_jmp_near_indirect());
        let stubs: BTreeSet<u64> = stubs.map(|i| i.ip()).collect();
        let mut sites: BTreeSet<u64> = code.callers(&stubs).into_values().flatten().collect();
        let calls = readers.iter().filter(|i| i.is_call_near_indirect());
        sites.extend(calls.map(|i| i.ip()));
        let count = |from: &HashSet<u64>| sites.iter().filter(|site| from.contains(site)).count();
        let first: Vec<_> = sites.iter().take(12).map(|s| format!("{s:x}")).collect();
        writeln!(
            text,
            "  {name}: sites={} from initializers={} from entry={} first=[{}]",
            sites.len(),
            count(&from_initializers),
            count(&from_entry),
            first.join(",")
        )
        .unwrap();
    }
    text
}
