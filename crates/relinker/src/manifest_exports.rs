use crate::layout::LaidOutModule;
use crate::{ExportManifest, RelinkError, RelinkInput};

pub(crate) fn collect(
    input: &RelinkInput,
    outputs: &[LaidOutModule],
) -> Result<Vec<ExportManifest>, RelinkError> {
    let mut exports = Vec::new();
    for (source, output) in input.modules.iter().zip(outputs) {
        for symbol in &source.image.dynamic.symbols {
            if symbol.section == loader::constants::SHN_UNDEF || !symbol.name.contains('#') {
                continue;
            }
            let identity = source
                .image
                .dynamic
                .symbol_identity(symbol)
                .map_err(|reason| {
                    RelinkError::new(&source.path, symbol.value, "symbol identity", reason)
                })?;
            exports.push(ExportManifest {
                module: source.path.clone(),
                library: identity.library,
                nid: identity.nid,
                address: symbol.value + (output.base - output.original_base),
            });
        }
    }
    exports.sort_by(|left, right| {
        (&left.library, &left.nid, &left.module).cmp(&(&right.library, &right.nid, &right.module))
    });
    Ok(exports)
}
