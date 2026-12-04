use super::fill::{Fill, record};
use super::{blit::draw, swapchain::Swapchain};
use crate::services::platform::{
    context::vk_error,
    resources::{Commands, Image},
};
use crate::services::present_split::{self as split, Part};
use crate::{constants::present as words, model::Error};
use ash::vk;

impl Swapchain {
    /// Shows `source` (black without one). A `fill` of `source` is recorded in the same
    /// submission and taken; it is left in place when no back buffer was acquired.
    pub fn present(
        &mut self,
        commands: &mut Commands,
        source: Option<&mut Image>,
        fill: &mut Option<Fill<'_>>,
        wait: u64,
    ) -> Result<bool, Error> {
        if self.failed {
            return Err(Error::Driver(words::FAILED.into()));
        }
        let result = self.submit_present(commands, source, fill, wait);
        if let Err(error) = &result {
            // Surface queries, acquire and present all fail here; the error is still returned.
            crate::services::close_gate::note(&format!("present failed: {error}"));
        }
        self.failed = result.is_err();
        result
    }

    fn submit_present(
        &mut self,
        commands: &mut Commands,
        source: Option<&mut Image>,
        fill: &mut Option<Fill<'_>>,
        wait: u64,
    ) -> Result<bool, Error> {
        commands.check()?;
        if !self.ensure()? {
            return Ok(false);
        }
        let Some(generation) = &mut self.generation else {
            return Ok(false);
        };
        let Some(signals) = &mut generation.signals else {
            return Err(Error::Driver(words::FAILED.into()));
        };
        let loader = ash::khr::swapchain::Device::new(&self.context.instance, &self.context.device);
        // Retires the previous acquisition: long done, as its submission has completed.
        let (acquire, fence) = split::timed(Part::AcquireWait, || signals.acquire())?;
        // SAFETY: one CPU slot; previous submission consumed its acquire semaphore. Failed
        // submissions poison the chain and cannot reach another acquire with a signaled semaphore.
        let next = split::timed(Part::Acquire, || unsafe {
            loader.acquire_next_image(generation.handle, wait, acquire, fence)
        });
        let (index, suboptimal) = match next {
            Ok(value) => value,
            Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => return Ok(false),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.extent = vk::Extent2D::default();
                return Ok(false);
            }
            Err(error) => return Err(vk_error("swapchain image acquire", error)),
        };
        generation.held = Some(index);
        signals.acquired();
        let (drawn, presented) = split::timed(Part::ImageWait, || signals.image(index as usize))?;
        let device = &self.context.device;
        let target = generation.images[index as usize];
        let mut source = source;
        // One submission: the retained image's fill in a batch that doesn't wait for the
        // swapchain image, then the clear and blit, which do (P07b).
        let extent = self.extent;
        let semaphores = (Some(acquire), Some(drawn));
        split::timed(Part::Submit, || match (source.is_some(), fill.take()) {
            (true, Some(fill)) => commands.run_split(
                semaphores,
                &mut source,
                |buffer, source| {
                    if let Some(image) = source.as_deref_mut() {
                        record(device, buffer, fill, image);
                    }
                },
                |buffer, source| {
                    draw(device, buffer, target, extent, source.as_deref_mut());
                    Ok(())
                },
            ),
            (_, unused) => {
                *fill = unused;
                commands.run(semaphores.0, semaphores.1, |buffer| {
                    draw(device, buffer, target, extent, source);
                    Ok(())
                })
            }
        })?;
        let (chains, indices, waits, fences) = ([generation.handle], [index], [drawn], [presented]);
        let mut retirement = vk::SwapchainPresentFenceInfoEXT::default().fences(&fences);
        let info = vk::PresentInfoKHR::default()
            .wait_semaphores(&waits)
            .swapchains(&chains)
            .image_indices(&indices)
            .push_next(&mut retirement);
        let result = split::timed(Part::Queue, || {
            self.context.queue.with(|queue| {
                // SAFETY: acquired image, completed render, unsignaled image-owned present
                // fence; maintenance1 was queried/enabled. The queue lock serializes queue API
                // calls.
                unsafe { loader.queue_present(queue, &info) }
            })
        });
        if enqueued(&result) {
            generation.held = None;
            signals.queued(index as usize);
        }
        match result {
            Ok(changed) => {
                if changed || suboptimal {
                    self.extent = vk::Extent2D::default();
                }
                Ok(true)
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.extent = vk::Extent2D::default();
                Ok(false)
            }
            Err(error) => Err(vk_error("present", error)),
        }
    }
}

/// Only OOM guarantees no queue side effects. Surface-lost/out-of-date still enqueue waits.
/// Unknown/device-lost outcomes retain fence ownership and fail terminally if it cannot retire.
fn enqueued(result: &Result<bool, vk::Result>) -> bool {
    !matches!(
        result,
        Err(vk::Result::ERROR_OUT_OF_HOST_MEMORY | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejected_surface_still_owns_the_present_wait() {
        for result in [
            Ok(false),
            Ok(true),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR),
            Err(vk::Result::ERROR_SURFACE_LOST_KHR),
        ] {
            assert!(enqueued(&result));
        }
        for error in [
            vk::Result::ERROR_OUT_OF_HOST_MEMORY,
            vk::Result::ERROR_OUT_OF_DEVICE_MEMORY,
        ] {
            assert!(!enqueued(&Err(error)));
        }
    }
}
