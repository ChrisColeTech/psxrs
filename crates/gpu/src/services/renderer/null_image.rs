//! The image a T# of type 0 binds. A type-0 descriptor names no image (`Invalid`): the console's
//! image unit reads it as zeros, so a draw that samples one still runs and the sample returns 0.
//! The binding is a 1 x 1 image of zeros, made once per draw like any other texture.
//! reference-matched: AMD Sea Islands ISA, the image descriptor's `TYPE` field (0 = invalid) and
//! the data-format table (0 = invalid); shadPS4 `video_core/amdgpu/resource.h:118-130` names the
//! same value `ImageType::Invalid`.

use shader::ImageShape;

use super::bound::set_up;
use super::request::{Bound, TextureBytes, TextureSpec};
use crate::model::Error;
use crate::model::descriptors::Texture;

/// A 1 x 1 R8G8B8A8_UNORM image whose texel is 0, read as a 2D image.
fn null_texture() -> Texture {
    Texture {
        address: 0,
        width: 1,
        height: 1,
        pitch: 1,
        data_format: 10,
        number_format: 0,
        channels: [4, 5, 6, 7],
        base_level: 0,
        last_level: 0,
        levels: 1,
        least_level: 0,
        tile_mode: 0,
        padded: false,
        kind: 9,
        depth: 1,
        base_layer: 0,
        last_layer: 0,
        neo: false,
    }
}

/// The binding for a T# of type 0.
pub(super) fn bound() -> Result<Bound, Error> {
    let (key, view, count) = set_up(&null_texture(), ImageShape::Plane)?;
    let bytes = vec![0; usize::try_from(count).unwrap_or(0)];
    Ok(Bound::Texture(TextureSpec {
        key,
        view,
        bytes: TextureBytes::New(bytes),
        stamp: None,
    }))
}
