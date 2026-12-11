//! How a texture's bytes compared with the ones its kept image was made from.

#[derive(Clone, Copy)]
pub(crate) enum Compared {
    Same,
    Changed,
    /// There was no image: the texture is new, or its image had to go.
    NotKept,
}

impl Compared {
    /// Not the same: `kept` is whether there was an image.
    pub fn different(kept: bool) -> Self {
        if kept { Self::Changed } else { Self::NotKept }
    }
}
