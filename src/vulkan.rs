mod buffer;
mod frame;
mod swapchain;

use frame::FrameSlot;
pub use swapchain::{AcquireError, PresentResult, PresentationFrame};

use ash::{
    khr,
    vk::{self, Handle, TaggedStructure},
};
use gpu_allocator::vulkan::{Allocator, AllocatorCreateDesc};
use sdl3::video::Window;
use std::ffi::CString;
use swapchain::Swapchain;

const API_VERSION: u32 = vk::API_VERSION_1_4;
const FRAMES_IN_FLIGHT: usize = 2;

pub struct Vulkan {
    // Keep the driver loaded through instance destruction.
    #[cfg(target_os = "macos")]
    _driver: libloading::Library,
    instance: ash::Instance,
    surfaces: khr::surface::Instance,
    surface: vk::SurfaceKHR,
    graphics: Option<GraphicsDevice>,
}

struct GraphicsDevice {
    gpu: vk::PhysicalDevice,
    device: ash::Device,
    allocator: Option<Allocator>,
    queue_family_index: u32,
    queue: GraphicsQueue,
    swapchain: Swapchain,
    slots: [FrameSlot; FRAMES_IN_FLIGHT],
    next_slot: usize,
}

pub struct GraphicsQueue {
    handle: vk::Queue,
    timeline: vk::Semaphore,
    last_submission: u64,
}

impl Vulkan {
    /// # Safety
    /// Keep the window and its SDL Vulkan loader alive until this context is dropped.
    pub unsafe fn new(window: &Window) -> Self {
        let proc_addr = window
            .subsystem()
            .vulkan_get_proc_address_function()
            .expect("SDL could not resolve vkGetInstanceProcAddr");

        // SDL and ash declare the same Vulkan ABI with different opaque handles.
        let functions = {
            let load_fun = |name: &std::ffi::CStr| {
                if name == c"vkGetInstanceProcAddr" {
                    proc_addr as *const std::ffi::c_void
                } else {
                    std::ptr::null()
                }
            };
            ash::StaticFn::load_checked(load_fun).expect("Missing Vulkan entry point")
        };

        let names = window
            .vulkan_instance_extensions()
            .expect("Failed to query SDL Vulkan instance extensions")
            .into_iter()
            .map(|name| CString::new(name).expect("SDL extension name contains a NUL byte"))
            .collect::<Vec<_>>();
        let mut extensions: Vec<_> = names.iter().map(|name| name.as_ptr()).collect();
        #[cfg(target_os = "macos")]
        extensions.push(ash::lunarg::direct_driver_loading::NAME.as_ptr());

        let app = vk::ApplicationInfo::default()
            .application_name(c"Calico")
            .api_version(API_VERSION);
        let info = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_extension_names(&extensions);
        let entry = unsafe { ash::Entry::from_static_fn(functions) };

        #[cfg(target_os = "macos")]
        let (driver, get_proc) = {
            let path = std::env::home_dir()
                .expect("Cannot locate home directory")
                .join("VulkanSDK/KosmicKrisp-1.4.370.0/lib/libvulkan_kosmickrisp.dylib");

            load_kosmickrisp(&path)
        };
        #[cfg(target_os = "macos")]
        let instance = create_macos_instance(&entry, info, get_proc);
        #[cfg(not(target_os = "macos"))]
        let instance = unsafe { entry.create_instance(&info, None) };
        let instance = instance.expect("vkCreateInstance failed");
        let mut vulkan = Self {
            #[cfg(target_os = "macos")]
            _driver: driver,
            surfaces: khr::surface::Instance::load(&entry, &instance),
            instance,
            surface: vk::SurfaceKHR::null(),
            graphics: None,
        };
        // SDL created the window using the same loader as the instance.
        let raw = unsafe { window.vulkan_create_surface(vulkan.instance.handle().as_raw() as _) }
            .expect("Failed to create the SDL Vulkan surface");
        vulkan.surface = vk::SurfaceKHR::from_raw(raw as u64);
        vulkan.graphics = Some(vulkan.create_device());
        vulkan
    }

    /// Returns false if the surface has no drawable area yet.
    pub fn recreate_swapchain(&mut self, size: (u32, u32), preferred_image_count: u32) -> bool {
        let graphics = self.graphics.as_mut().unwrap();
        graphics.swapchain.recreate(
            &graphics.device,
            graphics.gpu,
            &self.surfaces,
            self.surface,
            size,
            preferred_image_count,
        )
    }

    fn create_device(&self) -> GraphicsDevice {
        // All queried handles belong to this live instance and surface.
        for gpu in unsafe { self.instance.enumerate_physical_devices() }
            .expect("vkEnumeratePhysicalDevices failed")
        {
            let properties = unsafe { self.instance.get_physical_device_properties(gpu) };
            if properties.api_version < API_VERSION {
                continue;
            }
            let mut driver = vk::PhysicalDeviceDriverProperties::default();
            unsafe {
                let mut properties2 = vk::PhysicalDeviceProperties2::default().extend(&mut driver);
                self.instance
                    .get_physical_device_properties2(gpu, &mut properties2);
            }
            #[cfg(target_os = "macos")]
            if driver.driver_id != vk::DriverId::MESA_KOSMICKRISP {
                continue;
            }
            let extensions = unsafe { self.instance.enumerate_device_extension_properties(gpu) }
                .expect("vkEnumerateDeviceExtensionProperties failed");
            if !extensions
                .iter()
                .any(|ext| ext.extension_name_as_c_str() == Ok(khr::swapchain::NAME))
            {
                continue;
            }
            let mut supported12 = vk::PhysicalDeviceVulkan12Features::default();
            let mut supported13 = vk::PhysicalDeviceVulkan13Features::default();
            unsafe {
                let mut features = vk::PhysicalDeviceFeatures2::default()
                    .extend(&mut supported12)
                    .extend(&mut supported13);
                self.instance
                    .get_physical_device_features2(gpu, &mut features);
            }
            if supported12.timeline_semaphore == vk::FALSE
                || supported12.buffer_device_address == vk::FALSE
                || supported13.synchronization2 == vk::FALSE
                || supported13.dynamic_rendering == vk::FALSE
            {
                continue;
            }

            let families = unsafe {
                self.instance
                    .get_physical_device_queue_family_properties(gpu)
            };
            for (index, family) in families.iter().enumerate() {
                let index = index as u32;
                if !family.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                    || !unsafe {
                        self.surfaces
                            .get_physical_device_surface_support(gpu, index, self.surface)
                    }
                    .expect("vkGetPhysicalDeviceSurfaceSupportKHR failed")
                {
                    continue;
                }

                let queues = [vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(index)
                    .queue_priorities(&[1.0])];
                let extensions = [khr::swapchain::NAME.as_ptr()];
                let info = vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_extension_names(&extensions);
                let name = properties.device_name_as_c_str().unwrap_or(c"<unknown>");
                let driver = driver.driver_name_as_c_str().unwrap_or(c"<unknown>");
                // A fresh chain avoids enabling unrelated features from the query.
                let mut enabled12 = vk::PhysicalDeviceVulkan12Features::default()
                    .timeline_semaphore(true)
                    .buffer_device_address(true);
                let mut enabled13 = vk::PhysicalDeviceVulkan13Features::default()
                    .synchronization2(true)
                    .dynamic_rendering(true);
                let device = unsafe {
                    let info = info.extend(&mut enabled12).extend(&mut enabled13);
                    self.instance.create_device(gpu, &info, None)
                }
                .expect("vkCreateDevice failed");
                let mut graphics = GraphicsDevice {
                    gpu,
                    queue_family_index: index,
                    queue: GraphicsQueue {
                        handle: unsafe { device.get_device_queue(index, 0) },
                        timeline: vk::Semaphore::null(),
                        last_submission: 0,
                    },
                    swapchain: Swapchain::new(&self.instance, &device),
                    device,
                    allocator: None,
                    slots: Default::default(),
                    next_slot: 0,
                };
                assert_ne!(
                    graphics.queue.handle,
                    vk::Queue::null(),
                    "vkGetDeviceQueue returned a null graphics queue"
                );
                let allocator = Allocator::new(&AllocatorCreateDesc {
                    instance: self.instance.clone(),
                    physical_device: gpu,
                    device: graphics.device.clone(),
                    buffer_device_address: true,
                    debug_settings: Default::default(),
                    allocation_sizes: Default::default(),
                })
                .expect("Failed to create Vulkan memory allocator");
                graphics.allocator = Some(allocator);
                graphics.create_frame_resources();
                println!(
                    "Using {name:?} with driver {driver:?} and queue family {} for graphics and presentation",
                    graphics.queue_family_index
                );
                return graphics;
            }
        }
        #[cfg(target_os = "macos")]
        let driver = "KosmicKrisp";
        #[cfg(not(target_os = "macos"))]
        let driver = "a Vulkan driver";
        panic!(
            "Calico requires {driver} with Vulkan 1.4, swapchain, graphics/present support, \
             timeline semaphores, buffer device addresses, synchronization2 and dynamic rendering"
        );
    }
}

#[cfg(target_os = "macos")]
fn create_macos_instance(
    entry: &ash::Entry,
    info: vk::InstanceCreateInfo<'_>,
    get_proc: vk::PFN_vkGetInstanceProcAddr,
) -> Result<ash::Instance, vk::Result> {
    let drivers =
        [vk::DirectDriverLoadingInfoLUNARG::default().pfn_get_instance_proc_addr(Some(get_proc))];
    let mut list = vk::DirectDriverLoadingListLUNARG::default()
        .mode(vk::DirectDriverLoadingModeLUNARG::EXCLUSIVE)
        .drivers(&drivers);
    // The list has a null pNext and both it and drivers live through this call.
    unsafe { entry.create_instance(&info.extend(&mut list), None) }
}

#[cfg(target_os = "macos")]
fn load_kosmickrisp(
    path: &std::path::Path,
) -> (libloading::Library, vk::PFN_vkGetInstanceProcAddr) {
    // The SDK driver's ICD entry point has the vkGetInstanceProcAddr ABI.
    // The caller must keep the library loaded through instance destruction.
    let library = unsafe { libloading::Library::new(path) }
        .unwrap_or_else(|e| panic!("Failed to load KosmicKrisp at {}: {e}", path.display()));
    let get_proc = unsafe {
        *library
            .get::<vk::PFN_vkGetInstanceProcAddr>(b"vk_icdGetInstanceProcAddr\0")
            .expect("KosmicKrisp is missing vk_icdGetInstanceProcAddr")
    };
    (library, get_proc)
}

impl Drop for GraphicsDevice {
    fn drop(&mut self) {
        // Device loss also ends pending work. Other failures leave resource
        // lifetimes unknown, so we cannot safely continue teardown.
        match unsafe { self.device.device_wait_idle() } {
            Ok(()) | Err(vk::Result::ERROR_DEVICE_LOST) => {}
            Err(error) => panic!("vkDeviceWaitIdle failed during shutdown: {error:?}"),
        }
        self.swapchain.destroy(&self.device);
        self.destroy_frame_resources();
        // The allocator frees its remaining memory blocks through the live device.
        drop(self.allocator.take());
        unsafe { self.device.destroy_device(None) };
    }
}

impl Drop for Vulkan {
    fn drop(&mut self) {
        // Also handle partial initialization if surface or device creation failed.
        unsafe {
            drop(self.graphics.take());
            if self.surface != vk::SurfaceKHR::null() {
                self.surfaces.destroy_surface(self.surface, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}
