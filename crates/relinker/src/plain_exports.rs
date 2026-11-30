use std::collections::BTreeMap;

use crate::layout::LaidOutModule;
use crate::{ModuleInput, RelinkError};

pub(crate) fn collect(
    modules: &[ModuleInput],
    outputs: &[LaidOutModule],
) -> Result<BTreeMap<String, u64>, RelinkError> {
    let mut exports = BTreeMap::new();
    for (module, output) in modules.iter().zip(outputs) {
        let delta = output.base - output.original_base;
        for symbol in &module.image.dynamic.symbols {
            if symbol.section == loader::constants::SHN_UNDEF
                || symbol.name.is_empty()
                || symbol.name.contains('#')
            {
                continue;
            }
            let address = symbol.value.checked_add(delta).ok_or_else(|| {
                RelinkError::new(
                    &module.path,
                    symbol.value,
                    "plain export",
                    "address overflow",
                )
            })?;
            exports.entry(symbol.name.clone()).or_insert(address);
        }
    }
    Ok(exports)
}
