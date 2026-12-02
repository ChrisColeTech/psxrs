//! Late modules: what each needs when the title loads it, and the imports that wait for that.

use std::collections::BTreeSet;

use loader::constants::{PT_SCE_PROC_PARAM, SHN_UNDEF, STT_FUNC};

use crate::constants::{
    LATE_ARRAYS, LATE_SLOT_BYTES, LATE_UNBOUND, LATE_UNBOUND_MARGIN, LATE_UNBOUND_STEP, STB_WEAK,
};
use crate::layout::LaidOutModule;
use crate::{ImportPlan, ImportResolution, LateManifest, ModuleInput, RelinkError};

const R_X86_64_64: u32 = 1;
const R_X86_64_GLOB_DAT: u32 = 6;
const R_X86_64_JUMP_SLOT: u32 = 7;

/// `None` for a module that is started with the program.
pub(crate) fn manifest(module: &ModuleInput) -> Option<LateManifest> {
    module.late.then(|| LateManifest {
        refused: refused(module),
    })
}

/// Why the references do not settle how to start or stop the module. `DT_INIT` is its whole start
/// routine, called with `(args, argp, 0)`. shadPS4Plus passes the address of a process parameter
/// as the third argument (`core/linker.cpp:194-196`), which `DT_INIT` would call, and rps5e
/// passes 0. AnyPS5 also runs the init array after `DT_INIT` (`DynamicLoader.cpp`), and
/// shadPS4Plus and rps5e do not.
fn refused(module: &ModuleInput) -> Option<String> {
    let entries = &module.image.dynamic.entries;
    let size = |tag: i64| entries.iter().find(|entry| entry.0 == tag);
    if let Some((_, name)) = LATE_ARRAYS
        .iter()
        .find(|(tag, _)| size(*tag).is_some_and(|entry| entry.1 != 0))
    {
        return Some(format!("its {name} is not empty"));
    }
    let mut segments = module.image.segments.iter();
    if segments.any(|segment| segment.kind == PT_SCE_PROC_PARAM) {
        return Some("it has a process parameter".to_owned());
    }
    if size(loader::constants::DT_INIT).is_none() {
        return Some("it has no DT_INIT".to_owned());
    }
    None
}

/// The modules whose exports other modules are bound to only when the title loads them.
pub(crate) fn paths(modules: &[ModuleInput]) -> BTreeSet<&str> {
    let late = modules.iter().filter(|module| module.late);
    late.map(|module| module.path.as_str()).collect()
}

/// Checks the deferred imports, and points the slots of those that are not functions at
/// `LATE_UNBOUND`. (The lift runner points the functions at a host call that stops by name.)
/// `plans` have their mapped addresses. One write of eight bytes binds a slot, so it must be
/// eight aligned bytes. The references do not settle a weak one: rps5e leaves 0
/// (`relocator.rs:116-120`), and shadPS4Plus binds a stub (`core/linker.cpp:317-366`).
pub(crate) fn unbind(
    plans: &[ImportPlan],
    modules: &[ModuleInput],
    outputs: &mut [LaidOutModule],
) -> Result<(), RelinkError> {
    let kinds = [R_X86_64_64, R_X86_64_GLOB_DAT, R_X86_64_JUMP_SLOT];
    let mut symbols = BTreeSet::new();
    let deferred = || {
        let plans = plans.iter();
        plans.filter(|plan| plan.resolution == ImportResolution::Deferred)
    };
    symbols.extend(
        deferred()
            .filter(|plan| plan.symbol_kind != STT_FUNC)
            .map(|plan| (&plan.library, &plan.nid)),
    );
    for plan in deferred() {
        let refuse = |why: String| {
            let field = "import of a late module";
            Err(RelinkError::new(&plan.requester, plan.slot, field, why))
        };
        let mut pairs = modules.iter().zip(outputs.iter_mut());
        let Some((module, output)) = pairs.find(|(one, _)| one.path == plan.requester) else {
            return refuse("its module is not laid out".to_owned());
        };
        if !plan.slot.is_multiple_of(LATE_SLOT_BYTES) || !kinds.contains(&plan.relocation_kind) {
            let kind = plan.relocation_kind;
            return refuse(format!("relocation {kind} is not eight aligned bytes"));
        }
        if weak(module, plan.slot - (output.base - output.original_base)) {
            return refuse(format!("{}:{} is weak", plan.library, plan.nid));
        }
        let key = (&plan.library, &plan.nid);
        let Some(index) = symbols.iter().position(|symbol| *symbol == key) else {
            continue;
        };
        let start = LATE_UNBOUND.start + LATE_UNBOUND_MARGIN + index as u64 * LATE_UNBOUND_STEP;
        if start + LATE_UNBOUND_STEP > LATE_UNBOUND.end - LATE_UNBOUND_MARGIN {
            return refuse(format!("{} symbols are too many", symbols.len()));
        }
        // All of the symbol, and where in it the slot points, must be in its own step.
        let size = size(modules, plan);
        let Some(addend) = u64::try_from(plan.addend).ok().filter(|at| *at <= size) else {
            return refuse(format!("its addend {} is outside the symbol", plan.addend));
        };
        if size > LATE_UNBOUND_STEP {
            return refuse(format!("a symbol of {size:#x} bytes is too large"));
        }
        let Some(slot) = slot(output, plan.slot) else {
            return refuse("the slot is outside its module".to_owned());
        };
        slot.copy_from_slice(&(start + addend).to_le_bytes());
    }
    match symbols.is_empty() {
        true => Ok(()),
        false => outputs.iter().try_for_each(apart),
    }
}

/// The size of the symbol that a deferred import names, in the module that provides it.
fn size(modules: &[ModuleInput], plan: &ImportPlan) -> u64 {
    let mut modules = modules.iter();
    let provider = modules.find(|module| Some(&module.path) == plan.provider.as_ref());
    let symbols = provider.into_iter().flat_map(|module| {
        let symbols = module.image.dynamic.symbols.iter();
        symbols.map(|symbol| (&module.image.dynamic, symbol))
    });
    let named = symbols.filter(|(dynamic, symbol)| {
        symbol.section != SHN_UNDEF
            && dynamic
                .symbol_identity(symbol)
                .is_ok_and(|one| one.nid == plan.nid && one.library == plan.library)
    });
    named.map(|(_, symbol)| symbol.size).max().unwrap_or(0)
}

/// Refuses a module whose image reaches into the range where nothing is mapped.
fn apart(output: &LaidOutModule) -> Result<(), RelinkError> {
    let inside = output.segments.iter().find(|segment| {
        let end = segment.mapped_address + segment.bytes.len() as u64;
        segment.mapped_address < LATE_UNBOUND.end && end > LATE_UNBOUND.start
    });
    inside.map_or(Ok(()), |segment| {
        let why = "it reaches the range kept unmapped for late modules' data";
        Err(RelinkError::new(
            &output.path,
            segment.mapped_address,
            "module layout",
            why,
        ))
    })
}

/// Whether the symbol of the relocation at this (not mapped) address is weak.
fn weak(module: &ModuleInput, address: u64) -> bool {
    let dynamic = &module.image.dynamic;
    let mut relocations = dynamic.relocations.iter();
    relocations.any(|relocation| {
        let symbol = dynamic.symbols.get(relocation.symbol as usize);
        relocation.offset == address && symbol.is_some_and(|one| one.binding == STB_WEAK)
    })
}

/// `relocation::apply` has already listed these bytes as patched.
fn slot(output: &mut LaidOutModule, address: u64) -> Option<&mut [u8]> {
    output.segments.iter_mut().find_map(|segment| {
        let start = usize::try_from(address.checked_sub(segment.mapped_address)?).ok()?;
        segment
            .bytes
            .get_mut(start..start + LATE_SLOT_BYTES as usize)
    })
}
