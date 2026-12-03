//! A swapchain generation owns its image semaphores until all present fences retire.
use super::{render_use::RenderUse, signals::Signals, sync_device::VulkanSync};
use crate::services::platform::context::{Context, vk_error};
use crate::{constants::present as words, model::Error};
use ash::vk;
use std::sync::Arc;

pub(super) struct Generation {
    context: Arc<Context>,
    loader: ash::khr::swapchain::Device,
    pub handle: vk::SwapchainKHR,
    pub images: Vec<vk::Image>,
    pub signals: Option<Signals<VulkanSync>>,
    pub held: Option<u32>,
    pub render: RenderUse,
}

impl Generation {
    pub fn create(
        context: &Arc<Context>,
        info: &vk::SwapchainCreateInfoKHR<'_>,
    ) -> Result<Self, Error> {
        let loader = ash::khr::swapchain::Device::new(&context.instance, &context.device);
        // SAFETY: live surface and supported queue/format; generation owns the result.
        let handle = unsafe { loader.create_swapchain(info, None) }
            .map_err(|error| vk_error("swapchain creation", error))?;
        let mut result = Self {
            context: context.clone(),
            loader,
            handle,
            images: Vec::new(),
            signals: None,
            held: None,
            render: RenderUse::default(),
        };
        // SAFETY: newly created swapchain. Drop handles image query/partial signal failures.
        result.images = unsafe { result.loader.get_swapchain_images(handle) }
            .map_err(|error| vk_error("swapchain image query", error))?;
        result.signals = Some(Signals::create(
            VulkanSync(context.clone()),
            result.images.len(),
        )?);
        Ok(result)
    }

    pub fn retire(&mut self) -> Result<(), Error> {
        self.render.check()?;
        if let Some(signals) = &mut self.signals {
            signals.drain()?;
        }
        if let Some(index) = self.held {
            let maintenance = ash::ext::swapchain_maintenance1::Device::new(
                &self.context.instance,
                &self.context.device,
            );
            let indices = [index];
            let info = vk::ReleaseSwapchainImagesInfoEXT::default()
                .swapchain(self.handle)
                .image_indices(&indices);
            // SAFETY: acquire fence retired; render ownership has positive completion proof.
            // The image was never enqueued for presentation (including OOM present failures).
            unsafe { maintenance.release_swapchain_images(&info) }
                .map_err(|error| vk_error("unused acquired image release", error))?;
            self.held = None;
        }
        Ok(())
    }
}

impl Drop for Generation {
    fn drop(&mut self) {
        if let Err(error) = self.retire() {
            eprintln!("{}: {error}", words::RETIRE_FATAL);
            std::process::abort();
        }
        self.signals = None;
        // SAFETY: every past present fence signaled, and unused acquisition was released.
        unsafe { self.loader.destroy_swapchain(self.handle, None) };
    }
}
