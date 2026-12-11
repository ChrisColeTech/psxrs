use ash::vk;

use super::needs_view;

#[test]
fn transfer_images_have_no_view_but_shader_and_attachment_images_do() {
    let transfer = vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
    assert!(!needs_view(transfer));
    for usage in [
        vk::ImageUsageFlags::SAMPLED,
        vk::ImageUsageFlags::STORAGE,
        vk::ImageUsageFlags::COLOR_ATTACHMENT,
        vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
        vk::ImageUsageFlags::INPUT_ATTACHMENT,
    ] {
        assert!(needs_view(transfer | usage));
    }
}
