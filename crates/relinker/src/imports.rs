use std::collections::BTreeMap;

use crate::layout::LaidOutModule;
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
    let late = crate::late::paths(modules);
    let mut plans = Vec::new();
    for module in modules {
        let imports = module
            .image
            .dynamic
            .imports(&module.path)
            .map_err(|reason| RelinkError::new(&module.path, 0, "import identity", reason))?;
        for import in imports {
            let key = (import.library.clone(), import.nid.clone());
            let aliased = crate::constants::LIBRARY_ALIASES
                .iter()
                .filter(|(from, _)| *from == import.library)
                .find_map(|(_, to)| exports.get(&((*to).to_owned(), import.nid.clone())));
            let (resolution, provider) = exports.get(&key).or(aliased).map_or(
                (ImportResolution::Missing, None),
                |provider| {
                    let waits = *provider != module.path && late.contains(provider.as_str());
                    let resolution = match waits {
                        true => ImportResolution::Deferred,
                        false => ImportResolution::BundledGuest,
                    };
                    (resolution, Some(provider.clone()))
                },
            );
            plans.push(ImportPlan {
                requester: import.requester,
                slot: import.slot,
                nid: import.nid,
                library: import.library,
                resolution,
                provider,
                symbol_kind: import.symbol_kind,
                relocation_kind: import.relocation_kind,
                addend: import.addend,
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

pub(crate) fn relocate_slots(
    plans: &mut [ImportPlan],
    modules: &[ModuleInput],
    outputs: &[LaidOutModule],
) -> Result<(), RelinkError> {
    for plan in plans {
        let index = modules
            .iter()
            .position(|module| module.path == plan.requester)
            .ok_or_else(|| {
                RelinkError::new(
                    &plan.requester,
                    plan.slot,
                    "import requester",
                    "not laid out",
                )
            })?;
        let output = outputs.get(index).ok_or_else(|| {
            RelinkError::new(&plan.requester, plan.slot, "import layout", "not present")
        })?;
        plan.slot = plan
            .slot
            .checked_add(output.base - output.original_base)
            .ok_or_else(|| {
                RelinkError::new(
                    &plan.requester,
                    plan.slot,
                    "import slot",
                    "address overflow",
                )
            })?;
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use loader::model::{DynamicInfo, ElfImage};

    use super::*;

    #[test]
    fn relocated_module_slots_use_selected_addresses() {
        let module = ModuleInput {
            path: "module.prx".to_owned(),
            main: false,
            late: false,
            bytes: Vec::new(),
            image: ElfImage {
                file: "module.prx".to_owned(),
                elf_type: 0,
                entry: 0,
                segments: Vec::new(),
                dynamic: DynamicInfo::default(),
                eh_frame_roots: Vec::new(),
                cies: Vec::new(),
                fdes: Vec::new(),
            },
            code_extents: Vec::new(),
            protected_targets: Vec::new(),
        };
        let output = LaidOutModule {
            path: module.path.clone(),
            main: false,
            original_base: 0x1000,
            base: 0x5000,
            entry: 0x5000,
            tls_slot: None,
            tls: None,
            segments: Vec::new(),
        };
        let mut plans = vec![ImportPlan {
            requester: module.path.clone(),
            slot: 0x1200,
            nid: "nid".to_owned(),
            library: "library".to_owned(),
            resolution: ImportResolution::Missing,
            provider: None,
            symbol_kind: 2,
            relocation_kind: 7,
            addend: 0,
        }];
        relocate_slots(&mut plans, &[module], &[output]).expect("relocate slots");
        assert_eq!(plans[0].slot, 0x5200);
    }
}
