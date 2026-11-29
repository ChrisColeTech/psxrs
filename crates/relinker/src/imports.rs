use std::collections::BTreeMap;

use crate::{ImportPlan, ImportResolution, ModuleInput};

pub fn plan(modules: &[ModuleInput]) -> Vec<ImportPlan> {
    let mut exports = BTreeMap::<String, String>::new();
    for module in modules {
        for symbol in &module.image.dynamic.symbols {
            if symbol.section != loader::constants::SHN_UNDEF && !symbol.name.is_empty() {
                exports
                    .entry(nid(&symbol.name).to_owned())
                    .or_insert_with(|| module.path.clone());
            }
        }
    }
    let mut plans = Vec::new();
    for module in modules {
        for symbol in &module.image.dynamic.symbols {
            if symbol.section != loader::constants::SHN_UNDEF || symbol.name.is_empty() {
                continue;
            }
            let name = nid(&symbol.name);
            let library = library(&symbol.name);
            let (resolution, provider) = exports
                .get(name)
                .map_or((ImportResolution::Missing, None), |provider| {
                    (ImportResolution::BundledGuest, Some(provider.clone()))
                });
            plans.push(ImportPlan {
                requester: module.path.clone(),
                nid: name.to_owned(),
                library,
                resolution,
                provider,
            });
        }
    }
    plans.sort_by(|left, right| {
        (&left.requester, &left.library, &left.nid).cmp(&(
            &right.requester,
            &right.library,
            &right.nid,
        ))
    });
    plans.dedup();
    plans
}

fn nid(name: &str) -> &str {
    name.split_once('#').map_or(name, |(value, _)| value)
}

fn library(name: &str) -> String {
    name.split('#').nth(2).unwrap_or("unknown").to_owned()
}
