# Vulkan initialization

[Why Calico uses Vulkan](../decisions/0001-use-vulkan.md) explains the design
choice. The steps below describe what happens today.

## From window to device

1. [Application startup](../../src/main.rs) initializes SDL and creates
   a Vulkan-capable window.
2. [Vulkan::new](../../src/vulkan.rs) obtains `vkGetInstanceProcAddr` and the
   required instance extensions from SDL. This keeps ash and SDL on the same
   loader when SDL creates the surface for the new instance. On macOS, Calico
   selects [KosmicKrisp](../platforms/macos.md) during instance creation.
3. Calico requests [Vulkan 1.4](../decisions/0003-require-vulkan-1-4.md) and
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

## Open feature questions

Successful startup establishes only the requirements above. Before adopting
bindless access, check buffer device addresses, non-uniform indexing for each
resource type in use, descriptor limits and the update rules streaming requires
on the target drivers. Descriptor heaps and shader objects remain separate decisions.
