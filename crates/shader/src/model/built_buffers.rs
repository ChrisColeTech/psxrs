//! The V#s a program builds in registers, worked out for one draw from its user data and the
//! memory its tables are in.

use super::draw_values::{DrawValues, ReadDword};
use super::fetch_plan::needed;
use super::{CompiledShader, Error};

impl CompiledShader {
    /// Each built V#'s words for a draw with this user data, in the order of
    /// `resources.built`. A word that is not the same for the whole draw is refused.
    pub fn built_descriptors(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<[u32; 4]>, Error> {
        let built = &self.resources.built;
        if built.is_empty() {
            return Ok(Vec::new());
        }
        let roots = built.iter().flat_map(|resource| resource.descriptor);
        let mut draw = DrawValues::new(&self.ir, user_data, read);
        for id in needed(&self.ir, roots) {
            draw.add(id)?;
        }
        let descriptors = built.iter().enumerate().map(|(number, resource)| {
            let mut words = [0; 4];
            for (slot, id) in words.iter_mut().zip(resource.descriptor) {
                *slot = draw.word(id).ok_or_else(|| {
                    let text = format!(
                        "a word of built V# {number} (value {}) is not the same for a whole draw",
                        id.0
                    );
                    Error::InvalidIr(text)
                })?;
            }
            Ok(words)
        });
        descriptors.collect()
    }
}
