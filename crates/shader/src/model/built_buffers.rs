//! The V#s, S#s and T#s a program builds in registers (or loads at an offset the draw knows),
//! worked out for one draw from its user data and the memory its tables are in.

use super::draw_values::{DrawValues, ReadDword};
use super::fetch_plan::needed;
use super::{CompiledShader, Error, Generation, Program, ValueId};

/// Each descriptor's words, with the values `draw` reads. A word that is not the same for
/// the whole draw is refused.
pub(super) fn built_words<const N: usize>(
    program: &Program,
    descriptors: &[[ValueId; N]],
    draw: &mut DrawValues<'_>,
) -> Result<Vec<[u32; N]>, Error> {
    if descriptors.is_empty() {
        return Ok(Vec::new());
    }
    let roots = descriptors.iter().flatten().copied();
    for id in needed(program, roots) {
        draw.add(id)?;
    }
    let words = descriptors.iter().enumerate().map(|(number, descriptor)| {
        let mut words = [0; N];
        for (slot, id) in words.iter_mut().zip(descriptor) {
            *slot = draw.word(*id).ok_or_else(|| {
                let text = format!(
                    "a word of built descriptor {number} (value {}) is not the same for a whole \
                     draw",
                    id.0
                );
                Error::InvalidIr(text)
            })?;
        }
        Ok(words)
    });
    words.collect()
}

fn evaluate<const N: usize>(
    shader: &CompiledShader,
    descriptors: &[[ValueId; N]],
    user_data: &[u32],
    read: ReadDword<'_>,
) -> Result<Vec<[u32; N]>, Error> {
    let mut draw = DrawValues::new(&shader.ir, user_data, read, Generation::Gfx10);
    built_words(&shader.ir, descriptors, &mut draw)
}

impl CompiledShader {
    /// The values each built T# is made of, in the order of `resources.built_images`.
    pub(super) fn built_image_values(&self) -> Vec<[ValueId; 8]> {
        let built = self.resources.built_images.iter();
        built.map(|resource| resource.descriptor).collect()
    }

    /// Each built V#'s or S#'s words for a draw with this user data, in the order of
    /// `resources.built`.
    pub fn built_descriptors(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<[u32; 4]>, Error> {
        let built = self
            .resources
            .built
            .iter()
            .map(|resource| resource.descriptor);
        evaluate(self, &built.collect::<Vec<_>>(), user_data, read)
    }

    /// Each built T#'s words for a draw with this user data, in the order of
    /// `resources.built_images`.
    pub fn built_images(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<[u32; 8]>, Error> {
        evaluate(self, &self.built_image_values(), user_data, read)
    }

    /// The V# of each bindless table of T#s for a draw with this user data, in the order of
    /// `resources.table_images`.
    pub fn table_descriptors(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<[u32; 4]>, Error> {
        let tables = self.resources.table_images.iter();
        let tables: Vec<[ValueId; 4]> = tables.map(|resource| resource.table).collect();
        evaluate(self, &tables, user_data, read)
    }

    /// The V# of each bindless table of S#s for a draw with this user data, in the order of
    /// `resources.table_samplers`.
    pub fn sampler_table_descriptors(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<[u32; 4]>, Error> {
        let tables = self.resources.table_samplers.iter();
        let tables: Vec<[ValueId; 4]> = tables.map(|resource| resource.table).collect();
        evaluate(self, &tables, user_data, read)
    }
}
