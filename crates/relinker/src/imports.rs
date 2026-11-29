use std::collections::BTreeMap;

use crate::{ImportPlan, ImportResolution, ModuleInput, RelinkError};

pub fn plan(modules: &[ModuleInput]) -> Result<Vec<ImportPlan>, RelinkError> {
    let mut exports = BTreeMap::<(String, String), String>::new();
    for module in modules {
        for symbol in &module.image.dynamic.symbols {
            if symbol.section != loader::constants::SHN_UNDEF && symbol.name.contains('#') {
                let identity = identity(module, symbol, symbol.value)?;
                exports
                    .entry((identity.library, identity.nid))
                    .or_insert_with(|| module.path.clone());
            }
        }
    }
    let mut plans = Vec::new();
    for module in modules {
        let imports = module
            .image
            .dynamic
            .imports(&module.path)
            .map_err(|reason| RelinkError::new(&module.path, 0, "import identity", reason))?;
        for import in imports {
            let key = (import.library.clone(), import.nid.clone());
            let (resolution, provider) = exports
                .get(&key)
                .map_or((ImportResolution::Missing, None), |provider| {
                    (ImportResolution::BundledGuest, Some(provider.clone()))
                });
            plans.push(ImportPlan {
                requester: import.requester,
                slot: import.slot,
                nid: import.nid,
                library: import.library,
                resolution,
                provider,
            });
        }
    }
    plans.sort_by(|left, right| {
        (&left.requester, left.slot, &left.library, &left.nid).cmp(&(
            &right.requester,
            right.slot,
            &right.library,
            &right.nid,
        ))
    });
    plans.dedup();
    Ok(plans)
}

fn identity(
    module: &ModuleInput,
    symbol: &loader::model::Symbol,
    address: u64,
) -> Result<loader::model::SymbolIdentity, RelinkError> {
    module
        .image
        .dynamic
        .symbol_identity(symbol)
        .map_err(|reason| RelinkError::new(&module.path, address, "symbol identity", reason))
}
