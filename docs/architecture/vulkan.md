# Vulkan initialization

Calico uses Vulkan through ash in Rust. Learning modern Vulkan is one of
the goals of the engine. We manage memory, object lifetimes and synchronization
directly so we can trace what the CPU writes, what the GPU reads and when
resources can be reused. Introduce Vulkan-specific abstractions as concrete
examples reveal repeated work.

KosmicKrisp reported Vulkan 1.4.370 on the M1 Pro. A single Vulkan 1.4
baseline lets us use modern core APIs and excludes older devices even if
they support the bindless features we want. Revisit the baseline if a
shipping target requires an older version. If a target appears unable to
support an essential workload, reproduce the limitation with a small hardware
test before reconsidering Vulkan.

## From window to device

1. [Application startup](../../src/main.rs) initializes SDL and creates
   a Vulkan-capable window.
2. [Vulkan::new](../../src/vulkan.rs) obtains `vkGetInstanceProcAddr` and the
   required instance extensions from SDL. This keeps ash and SDL on the same
   loader when SDL creates the surface for the new instance. On macOS, Calico
   selects [KosmicKrisp](../platforms/macos.md) during instance creation.
3. Calico requests Vulkan 1.4 and
   checks physical devices in enumeration order, skipping devices below 1.4.
   On macOS, the driver ID must be `MESA_KOSMICKRISP`.
4. The device must support `VK_KHR_swapchain` and have one queue family that
   supports both graphics and presentation to this surface. Calico requests
   one queue from the first matching family and enables the extension on the
   logical device. It hasn't created a swapchain yet.

Calico skips unsuitable devices and queue families. If no candidate qualifies
or a required initialization call fails, startup panics at the failure site.

## Ownership and shutdown

In `main()`, the window is declared before the Vulkan context. Rust drops
locals in reverse declaration order, so the window and SDL's loader stay
alive through Vulkan teardown. Each iteration polls pending SDL events
without waiting for new input. The loop currently runs uncapped.

On exit, the context destroys the logical device, surface and instance in that
order. On macOS, it then releases the KosmicKrisp library.
If surface or device creation panics, unwinding drops the partially
initialized context. No GPU work is submitted yet, so shutdown has no outstanding work to wait for.

## Feature coverage

Startup verifies the API version and queue and extension requirements above.
Device creation does not yet enable the features for vertex pulling, bindless
textures or timeline semaphores. Query the individual features and limits on
each target driver as those paths are implemented.
