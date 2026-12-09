//! The storage image a draw's store writes (`texture_batch.rs::stage`): made anew every time,
//! since the program writes it, left in `GENERAL` for the draw, and read back and let go after
//! it (`docs/waves/M7.md` §20).

use ash::vk;

use super::Textures;
use crate::model::Error;
use crate::services::platform::resources::{HostBuffer, Image};
use crate::services::renderer::request::TextureSpec;

impl Textures {
    /// A storage image of `texture`, made anew every time: a draw's program writes it, so no
    /// kept copy can be the one to bind, and its texels are not compared.
    pub fn storage(&mut self, texture: &TextureSpec) -> Result<Image, Error> {
        let mut bytes = Vec::new();
        let mut staged = self.stage(true, 0, &texture.key, texture.bytes.bytes(), &mut bytes)?;
        let device = &self.context.device;
        let source = vk::BufferUsageFlags::TRANSFER_SRC;
        let mut staging = HostBuffer::create(&self.context, bytes.len() as u64, source)?;
        staging.bytes_mut()[..bytes.len()].copy_from_slice(&bytes);
        let mut images = [&mut staged];
        self.commands.run(None, None, |buffer| {
            let (writing, general) = (
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::GENERAL,
            );
            for it in images.iter_mut() {
                it.image.transition(buffer, writing);
                // SAFETY: the staging buffer holds every region's tight rows, the image is in
                // the transfer layout and each region is one of its whole levels.
                unsafe {
                    device.cmd_copy_buffer_to_image(
                        buffer,
                        staging.buffer,
                        it.image.image,
                        writing,
                        &it.regions,
                    );
                }
                it.image.transition(buffer, general);
            }
            Ok(())
        })?;
        Ok(staged.image)
    }
}
