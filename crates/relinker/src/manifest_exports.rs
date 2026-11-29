use crate::layout::LaidOutModule;
use crate::{ExportManifest, RelinkInput};

pub(crate) fn collect(input: &RelinkInput, outputs: &[LaidOutModule]) -> Vec<ExportManifest> {
    let mut exports = Vec::new();
    for (source, output) in input.modules.iter().zip(outputs) {
        for symbol in &source.image.dynamic.symbols {
            if symbol.section == loader::constants::SHN_UNDEF || symbol.name.is_empty() {
                continue;
            }
            let mut parts = symbol.name.split('#');
            let nid = parts.next().unwrap_or_default();
            let _module = parts.next();
            let library = parts.next().unwrap_or("unknown");
            exports.push(ExportManifest {
                module: source.path.clone(),
                library: library.to_owned(),
                nid: nid.to_owned(),
                address: symbol.value + (output.base - output.original_base),
            });
        }
    }
    exports.sort_by(|left, right| {
        (&left.library, &left.nid, &left.module).cmp(&(&right.library, &right.nid, &right.module))
    });
    exports
}
