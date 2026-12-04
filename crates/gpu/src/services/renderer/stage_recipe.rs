//! A stage's first-pass module, kept by what made its key (F5's narrower recipe,
//! X9-PRESENT): the program and fetch shader as kept (`Sources`, checked every draw), the
//! input enable and the user data held to `SHAPE_BITS`, as `Key::new` holds it. The same of
//! each is the same key, so a draw with them takes the module without building or hashing
//! the key. Every read and check before and after it is as before.

use std::sync::Arc;

use shader::FetchShader;

use super::super::module_key::SHAPE_BITS;
use super::super::modules::{Module, Modules, Program};
use crate::constants::KEPT_MODULES;

/// The program, the fetch shader and the input enable that a recipe is for.
pub(super) type Made<'a> = (&'a Arc<Program>, Option<&'a Arc<FetchShader>>, u32);

/// A kept recipe: what it was made from (held, so their addresses name only them), the user
/// data held to `SHAPE_BITS`, and the module.
pub(in crate::services::renderer) type Recipe = (
    Arc<Program>,
    Option<Arc<FetchShader>>,
    Vec<u32>,
    Arc<Module>,
);

fn id((program, fetch, input_enable): Made<'_>) -> (usize, usize, u32) {
    let fetch = fetch.map_or(0, |it| Arc::as_ptr(it) as usize);
    (Arc::as_ptr(program) as usize, fetch, input_enable)
}

/// The kept first-pass module for this program, fetch shader, input enable and user data.
pub(super) fn first(modules: &Modules, made: Made<'_>, user: &[u32]) -> Option<Arc<Module>> {
    let (program, fetch, _) = made;
    let (held, held_fetch, shapes, module) = modules.recipes.get(&id(made))?;
    let same_fetch = match (held_fetch, fetch) {
        (Some(held), Some(fetch)) => Arc::ptr_eq(held, fetch),
        (None, None) => true,
        _ => false,
    };
    let same_user = shapes.len() == user.len()
        && shapes
            .iter()
            .zip(user)
            .all(|(shape, word)| *shape == word & SHAPE_BITS);
    (Arc::ptr_eq(held, program) && same_fetch && same_user).then(|| Arc::clone(module))
}

/// Keeps `module` as the recipe for this program, fetch shader, input enable and user data.
pub(super) fn keep(modules: &mut Modules, made: Made<'_>, user: &[u32], module: &Arc<Module>) {
    let (program, fetch, _) = made;
    if first(modules, made, user).is_some_and(|held| Arc::ptr_eq(&held, module)) {
        return;
    }
    if modules.recipes.len() >= KEPT_MODULES {
        modules.recipes.clear();
    }
    let shapes = user.iter().map(|word| word & SHAPE_BITS).collect();
    let recipe = (
        Arc::clone(program),
        fetch.cloned(),
        shapes,
        Arc::clone(module),
    );
    modules.recipes.insert(id(made), recipe);
}
