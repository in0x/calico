use ash::{
    khr,
    vk::{self, Handle, TaggedStructure},
};
use sdl3::video::Window;
use std::ffi::CString;

const API_VERSION: u32 = vk::API_VERSION_1_4;

pub struct Vulkan {
    // Only drop driver lib after the Vulkan instance is destroyed.
    #[cfg(target_os = "macos")]
    _driver: libloading::Library,
    instance: ash::Instance,
    surfaces: khr::surface::Instance,
    surface: vk::SurfaceKHR,
    device: Option<ash::Device>,
}

impl Vulkan {
    /// # Safety
    /// Keep the window and its SDL Vulkan loader alive until this context is dropped.
    pub unsafe fn new(window: &Window) -> Result<Self, ()> {
        let proc_addr = window
            .subsystem()
            .vulkan_get_proc_address_function()
            .ok_or_else(|| eprintln!("SDL could not resolve vkGetInstanceProcAddr"))?;
        // SDL and ash declare the same Vulkan ABI with different opaque handles.
        let functions = ash::StaticFn::load_checked(|name| {
            if name == c"vkGetInstanceProcAddr" {
                proc_addr as *const _
            } else {
                std::ptr::null()
            }
        })
        .map_err(|_| eprintln!("Missing Vulkan entry point"))?;
        let entry = unsafe { ash::Entry::from_static_fn(functions) };
        let names = window
            .vulkan_instance_extensions()
            .map_err(|e| eprintln!("Query instance extensions: {e}"))?
            .into_iter()
            .map(CString::new)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| eprintln!("Invalid SDL extension name"))?;
        let extensions: Vec<_> = names.iter().map(|name| name.as_ptr()).collect();
        #[cfg(target_os = "macos")]
        let extensions = {
            let mut extensions = extensions;
            extensions.push(ash::lunarg::direct_driver_loading::NAME.as_ptr());
            extensions
        };
        let app = vk::ApplicationInfo::default()
            .application_name(c"Calico")
            .api_version(API_VERSION);
        let info = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_extension_names(&extensions);
        #[cfg(target_os = "macos")]
        let (instance, driver) = create_macos_instance(&entry, info)?;
        #[cfg(not(target_os = "macos"))]
        let instance = unsafe { entry.create_instance(&info, None) }
            .map_err(|e| eprintln!("vkCreateInstance: {e:?} ({})", e.as_raw()))?;
        let mut vulkan = Self {
            #[cfg(target_os = "macos")]
            _driver: driver,
            surfaces: khr::surface::Instance::load(&entry, &instance),
            instance,
            surface: vk::SurfaceKHR::null(),
            device: None,
        };
        // SDL created the window using the same loader as the instance.
        let raw = unsafe { window.vulkan_create_surface(vulkan.instance.handle().as_raw() as _) }
            .map_err(|e| eprintln!("Create Vulkan surface: {e}"))?;
        vulkan.surface = vk::SurfaceKHR::from_raw(raw as u64);
        vulkan.device = Some(vulkan.create_device()?);
        Ok(vulkan)
    }

    fn create_device(&self) -> Result<ash::Device, ()> {
        // All queried handles belong to this live instance and surface.
        for gpu in unsafe { self.instance.enumerate_physical_devices() }
            .map_err(|e| eprintln!("vkEnumeratePhysicalDevices: {e:?} ({})", e.as_raw()))?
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
                .map_err(|e| {
                    eprintln!(
                        "vkEnumerateDeviceExtensionProperties: {e:?} ({})",
                        e.as_raw()
                    )
                })?;
            if !extensions
                .iter()
                .any(|ext| ext.extension_name_as_c_str() == Ok(khr::swapchain::NAME))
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
                    .map_err(|e| {
                        eprintln!(
                            "vkGetPhysicalDeviceSurfaceSupportKHR: {e:?} ({})",
                            e.as_raw()
                        )
                    })?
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
                let device = unsafe { self.instance.create_device(gpu, &info, None) }
                    .map_err(|e| eprintln!("vkCreateDevice: {e:?} ({})", e.as_raw()))?;
                eprintln!(
                    "Calico: {name:?}, driver {driver:?}, graphics/present queue family {index}"
                );
                return Ok(device);
            }
        }
        #[cfg(target_os = "macos")]
        let message =
            "Calico requires KosmicKrisp with Vulkan 1.4, swapchain and graphics/present support";
        #[cfg(not(target_os = "macos"))]
        let message = "No Vulkan 1.4 device with swapchain and graphics/present support";
        eprintln!("{message}");
        Err(())
    }
}

#[cfg(target_os = "macos")]
fn create_macos_instance(
    entry: &ash::Entry,
    info: vk::InstanceCreateInfo<'_>,
) -> Result<(ash::Instance, libloading::Library), ()> {
    let path = std::env::home_dir()
        .ok_or_else(|| eprintln!("Cannot locate home directory"))?
        .join("VulkanSDK/KosmicKrisp-1.4.370.0/lib/libvulkan_kosmickrisp.dylib");

    // Load the SDK driver by absolute path. Its ICD entry point has the
    // vkGetInstanceProcAddr ABI and must remain callable until instance teardown.
    let library = unsafe { libloading::Library::new(&path) }
        .map_err(|e| eprintln!("Load KosmicKrisp at {}: {e}", path.display()))?;
    let get_proc =
        unsafe { library.get::<vk::PFN_vkGetInstanceProcAddr>(b"vk_icdGetInstanceProcAddr\0") }
            .map_err(|e| eprintln!("Resolve vk_icdGetInstanceProcAddr: {e}"))?;
    let drivers = [
        vk::DirectDriverLoadingInfoLUNARG::default().pfn_get_instance_proc_addr(Some(*get_proc))
    ];
    let mut list = vk::DirectDriverLoadingListLUNARG::default()
        .mode(vk::DirectDriverLoadingModeLUNARG::EXCLUSIVE)
        .drivers(&drivers);
    // The list has a null pNext and both it and drivers live through this call.
    let instance =
        unsafe { entry.create_instance(&info.extend(&mut list), None) }.map_err(|e| {
            eprintln!(
                "vkCreateInstance with VK_LUNARG_direct_driver_loading: {e:?} ({})",
                e.as_raw()
            )
        })?;
    Ok((instance, library))
}

impl Drop for Vulkan {
    fn drop(&mut self) {
        // No work is submitted yet. Tear down in reverse order, including
        // partial initialization if surface or device creation failed.
        unsafe {
            if let Some(device) = &self.device {
                device.destroy_device(None);
            }
            if self.surface != vk::SurfaceKHR::null() {
                self.surfaces.destroy_surface(self.surface, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}
