use super::{FrameSlot, GraphicsQueue};
use ash::{khr, vk};

pub struct Swapchain {
    loader: khr::swapchain::Device,
    handle: vk::SwapchainKHR,
    extent: vk::Extent2D,
    images: Vec<SwapchainImage>,
}

#[derive(Default)]
pub struct SwapchainImage {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub render_finished: vk::Semaphore,
}

pub enum AcquireError {
    OutOfDate,
    Timeout,
}

#[must_use]
pub struct PresentationFrame<'a> {
    pub target: &'a SwapchainImage,
    pub extent: vk::Extent2D,
    pub acquired: vk::Semaphore,
    swapchain: &'a Swapchain,
    index: u32,
    suboptimal: bool,
}

#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub enum PresentResult {
    Presented { recreate: bool },
    OutOfDate,
}

impl Swapchain {
    pub(super) fn new(instance: &ash::Instance, device: &ash::Device) -> Self {
        Self {
            loader: khr::swapchain::Device::load(instance, device),
            handle: vk::SwapchainKHR::null(),
            extent: vk::Extent2D::default(),
            images: Vec::new(),
        }
    }

    pub(super) fn recreate(
        &mut self,
        device: &ash::Device,
        gpu: vk::PhysicalDevice,
        surfaces: &khr::surface::Instance,
        surface: vk::SurfaceKHR,
        (width, height): (u32, u32),
        preferred_image_count: u32,
    ) -> bool {
        let caps = unsafe { surfaces.get_physical_device_surface_capabilities(gpu, surface) }
            .expect("vkGetPhysicalDeviceSurfaceCapabilitiesKHR failed");
        let extent = surface_extent(&caps, width, height);
        if extent.width == 0 || extent.height == 0 {
            return false;
        }

        let formats = unsafe { surfaces.get_physical_device_surface_formats(gpu, surface) }
            .expect("vkGetPhysicalDeviceSurfaceFormatsKHR failed");
        let preferred = vk::SurfaceFormatKHR {
            format: vk::Format::B8G8R8A8_SRGB,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
        };
        let format = if formats.contains(&preferred) {
            preferred
        } else {
            let fallback = *formats.first().expect("Surface has no swapchain formats");
            println!(
                "Preferred swapchain format {:?} with color space {:?} is unavailable. Using {:?} with color space {:?}.",
                preferred.format, preferred.color_space, fallback.format, fallback.color_space
            );
            fallback
        };

        use vk::CompositeAlphaFlagsKHR as Alpha;
        let alpha = [
            Alpha::OPAQUE,
            Alpha::INHERIT,
            Alpha::PRE_MULTIPLIED,
            Alpha::POST_MULTIPLIED,
        ]
        .into_iter()
        .find(|&mode| caps.supported_composite_alpha.contains(mode))
        .expect("Surface has no supported composite alpha mode");

        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(image_count(&caps, preferred_image_count))
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(alpha)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true);

        if self.handle != vk::SwapchainKHR::null() {
            unsafe { device.device_wait_idle() }.expect("vkDeviceWaitIdle failed on resize");
            self.destroy(device);
        }
        self.extent = extent;
        self.handle = unsafe { self.loader.create_swapchain(&info, None) }
            .expect("vkCreateSwapchainKHR failed");
        let images = unsafe { self.loader.get_swapchain_images(self.handle) }
            .expect("vkGetSwapchainImagesKHR failed");
        for image in images {
            let view = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format.format)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .level_count(1)
                        .layer_count(1),
                );
            // Track partial creation so teardown can release either handle.
            self.images.push(SwapchainImage {
                image,
                ..Default::default()
            });
            let entry = self.images.last_mut().unwrap();
            entry.view = unsafe { device.create_image_view(&view, None) }
                .expect("vkCreateImageView failed for swapchain image");
            entry.render_finished =
                unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }
                    .expect("Failed to create render-finished semaphore");
        }
        println!(
            "Created {}x{} swapchain with format {:?} and {} images (preferred {preferred_image_count})",
            extent.width,
            extent.height,
            format.format,
            self.images.len()
        );
        true
    }

    /// # Safety
    /// Use a slot from this device whose previous acquisition wait has
    /// completed. After successful acquisition, even if suboptimal, submit
    /// the semaphore wait through this slot so wait_for_frame_slot covers it.
    pub unsafe fn acquire(&self, slot: &FrameSlot) -> Result<PresentationFrame<'_>, AcquireError> {
        if self.handle == vk::SwapchainKHR::null() {
            return Err(AcquireError::OutOfDate);
        }
        // A surface may stop making progress. Return to SDL periodically.
        let acquired = unsafe {
            self.loader.acquire_next_image(
                self.handle,
                100_000_000,
                slot.acquired,
                vk::Fence::null(),
            )
        };
        let (index, suboptimal) = match acquired {
            Ok(result) => result,
            Err(vk::Result::TIMEOUT) => return Err(AcquireError::Timeout),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Err(AcquireError::OutOfDate),
            Err(error) => panic!("vkAcquireNextImageKHR failed: {error:?}"),
        };
        Ok(PresentationFrame {
            target: &self.images[index as usize],
            extent: self.extent,
            acquired: slot.acquired,
            swapchain: self,
            index,
            suboptimal,
        })
    }

    pub(super) fn destroy(&mut self, device: &ash::Device) {
        // The caller waits for idle. The swapchain owns the images.
        unsafe {
            for entry in self.images.drain(..) {
                device.destroy_semaphore(entry.render_finished, None);
                device.destroy_image_view(entry.view, None);
            }
            if self.handle != vk::SwapchainKHR::null() {
                self.loader.destroy_swapchain(self.handle, None);
                self.handle = vk::SwapchainKHR::null();
            }
        }
    }
}

impl PresentationFrame<'_> {
    /// # Safety
    /// Use the graphics/present queue for this swapchain. The image must
    /// transition to PRESENT_SRC_KHR before its submitted render_finished signal.
    pub unsafe fn present(self, queue: &mut GraphicsQueue) -> PresentResult {
        let finished = [self.target.render_finished];
        let handles = [self.swapchain.handle];
        let indices = [self.index];
        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&finished)
            .swapchains(&handles)
            .image_indices(&indices);
        let result = unsafe { self.swapchain.loader.queue_present(queue.handle, &present) };
        presentation_result(self.suboptimal, result)
    }
}

fn presentation_result(
    acquire_suboptimal: bool,
    result: Result<bool, vk::Result>,
) -> PresentResult {
    match result {
        Ok(present_suboptimal) => PresentResult::Presented {
            recreate: acquire_suboptimal || present_suboptimal,
        },
        Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => PresentResult::OutOfDate,
        Err(error) => panic!("vkQueuePresentKHR failed: {error:?}"),
    }
}

fn surface_extent(caps: &vk::SurfaceCapabilitiesKHR, width: u32, height: u32) -> vk::Extent2D {
    // Vulkan sets both dimensions to UINT32_MAX when we can choose the extent.
    let fixed_extent = (caps.current_extent.width != u32::MAX).then_some(caps.current_extent);
    fixed_extent.unwrap_or_else(|| {
        let min = caps.min_image_extent;
        let max = caps.max_image_extent;
        vk::Extent2D {
            width: width.clamp(min.width, max.width),
            height: height.clamp(min.height, max.height),
        }
    })
}

fn image_count(caps: &vk::SurfaceCapabilitiesKHR, preferred: u32) -> u32 {
    let count = preferred.max(caps.min_image_count);
    if caps.max_image_count == 0 {
        count
    } else {
        count.min(caps.max_image_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suboptimal_frames_count_as_presented_and_request_recreation() {
        use PresentResult::*;
        assert_eq!(
            presentation_result(false, Ok(false)),
            Presented { recreate: false }
        );
        assert_eq!(
            presentation_result(true, Ok(false)),
            Presented { recreate: true }
        );
        assert_eq!(
            presentation_result(false, Ok(true)),
            Presented { recreate: true }
        );
        assert_eq!(
            presentation_result(true, Err(vk::Result::ERROR_OUT_OF_DATE_KHR)),
            OutOfDate
        );
    }

    #[test]
    fn image_count_respects_both_limits_and_unbounded_maximum() {
        let mut caps = vk::SurfaceCapabilitiesKHR::default()
            .min_image_count(2)
            .max_image_count(3);
        assert_eq!(image_count(&caps, 1), 2);
        assert_eq!(image_count(&caps, 2), 2);
        assert_eq!(image_count(&caps, 3), 3);
        assert_eq!(image_count(&caps, 4), 3);
        caps.max_image_count = 0;
        assert_eq!(image_count(&caps, 3), 3);
    }

    #[test]
    fn fixed_extent_wins_even_when_minimized() {
        let mut caps = vk::SurfaceCapabilitiesKHR::default();
        assert_eq!(surface_extent(&caps, 800, 600), vk::Extent2D::default());
        caps.current_extent = vk::Extent2D {
            width: 1600,
            height: 1200,
        };
        assert_eq!(surface_extent(&caps, 800, 600), caps.current_extent);
    }

    #[test]
    fn variable_extent_clamps_pixel_dimensions_independently() {
        let caps = vk::SurfaceCapabilitiesKHR::default()
            .current_extent(vk::Extent2D {
                width: u32::MAX,
                height: u32::MAX,
            })
            .min_image_extent(vk::Extent2D {
                width: 64,
                height: 64,
            })
            .max_image_extent(vk::Extent2D {
                width: 2048,
                height: 2048,
            });
        assert_eq!(
            surface_extent(&caps, 32, 4096),
            vk::Extent2D {
                width: 64,
                height: 2048
            }
        );
    }
}
