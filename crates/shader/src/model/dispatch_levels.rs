//! The mip level a dispatch's stored images are bound at. A storage view has one level, so the
//! device binds the image's view of the level its texel stores and loads name, relative to the
//! T#'s base level: every texel access through a binding must name the same level, one number
//! for the dispatch (`dispatch_texels.rs`). The module itself ignores the level: its
//! coordinates and sizes are those of the bound view.

use super::dispatch_module::{DispatchModule, refuse};
use super::dispatch_texels::constant_level;
use super::draw_values::{DrawValues, ReadDword};
use super::memory_access::Place;
use super::thread_address::{AXES, ThreadAddresses};
use super::{Error, ValueId, ValueKind};

/// The level of each binding with a texel access, as the accesses name it.
type Levels = Vec<(u32, u32)>;

impl DispatchModule {
    /// Each stored image binding's level, from the accesses' places, and that every access of
    /// a binding names the same one. A size query of a stored image answers for the bound
    /// view, which is the T#'s own level 0 only at level 0: it is refused at another.
    pub(super) fn access_levels(&self, addresses: &ThreadAddresses) -> Result<Levels, Error> {
        let mut levels: Levels = Vec::new();
        for access in &self.accesses {
            let Place::Texel(_, level) = access.place else {
                continue;
            };
            let binding = access.binding;
            let level = constant_level(binding, level, addresses)?;
            match levels.iter().find(|it| it.0 == binding) {
                Some((_, first)) if *first != level => {
                    return refuse(format!(
                        "image accesses through binding {binding} name mip levels {first} and \
                         {level}: the device binds one level"
                    ));
                }
                Some(_) => {}
                None => levels.push((binding, level)),
            }
        }
        let program = &self.shader.ir;
        let images = &self.shader.resources.images;
        for value in &program.values {
            let ValueKind::ImageInfo { image, .. } = &value.kind else {
                continue;
            };
            let found = images.iter().find(|it| it.value == *image);
            let Some(binding) = found.map(|it| it.binding) else {
                continue;
            };
            if levels.iter().any(|it| it.0 == binding && it.1 != 0) {
                return refuse(format!(
                    "a size query of the image at binding {binding}, stored to at a mip level \
                     other than 0"
                ));
            }
        }
        Ok(levels)
    }

    /// The mip level each image binding with a texel access is bound at (0 for the rest),
    /// by binding: the values come from the dispatch's words, as `image_words`'s do.
    pub fn image_levels(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<(u32, u32)>, Error> {
        let mut values = DrawValues::new(&self.shader.ir, user_data, read, self.generation);
        let roots = self
            .accesses
            .iter()
            .filter_map(|access| match access.place {
                Place::Texel(_, level) => level,
                _ => None,
            });
        let needed = mark(&self.shader.ir, roots.collect());
        // Any thread number makes a value more than one number; this only needs them nonzero.
        let addresses = ThreadAddresses::new(&self.shader.ir, &needed, &mut values, [1; AXES])?;
        self.access_levels(&addresses)
    }
}

impl DispatchModule {
    /// The values the accesses' places are made from.
    pub(super) fn needed(&self) -> Vec<bool> {
        let places = self.accesses.iter().flat_map(|access| {
            let record = access.record.map(|(index, inside)| [index, inside]);
            access.place.values().chain(record.into_iter().flatten())
        });
        mark(&self.shader.ir, places.collect())
    }
}

/// The values a level is made from, marked.
pub(super) fn mark(program: &super::Program, roots: Vec<ValueId>) -> Vec<bool> {
    let mut needed = vec![false; program.values.len()];
    let mut open = roots;
    while let Some(id) = open.pop() {
        let index = id.0 as usize;
        if let (Some(flag @ false), Some(value)) =
            (needed.get_mut(index), program.values.get(index))
        {
            *flag = true;
            open.extend(value.kind.operands());
        }
    }
    needed
}
