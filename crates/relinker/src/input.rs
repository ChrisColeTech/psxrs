use std::path::Path;

use crate::{CodeExtent, ModuleInput, RelinkError, RelinkInput};
use loader::model::Generation;

pub fn load(source: &Path) -> Result<RelinkInput, RelinkError> {
    let source = package::open_executables(source)?;
    let generation = Generation::from(source.game.console);
    let mut modules = Vec::with_capacity(source.files.len());
    for file in source.files {
        let image = loader::formats::parse(&file.path, &file.bytes)?;
        let roots = loader::analysis::roots::strong(&image);
        let analysis = loader::analysis::cfg::analyze(&image, &file.bytes, &roots)?;
        modules.push(ModuleInput {
            path: file.path,
            main: file.is_main,
            late: file.late,
            bytes: file.bytes,
            image,
            code_extents: analysis
                .code_extents
                .into_iter()
                .map(|(address, size)| CodeExtent { address, size })
                .collect(),
            protected_targets: roots,
        });
    }
    // Late modules come last, so they move no other module's address, TLS block or TLS number.
    modules.sort_by(|left, right| {
        (!left.main, left.late, &left.path).cmp(&(!right.main, right.late, &right.path))
    });
    Ok(RelinkInput {
        generation,
        title: source.game.title,
        title_id: source.game.title_id,
        modules,
    })
}
