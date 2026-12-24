# Vulkan renderer

Keep Vulkan's resource ownership, data movement and synchronization visible
through the Rust API. A reader should be able to trace what the CPU writes,
what the GPU reads and when memory can be reused. Introduce abstractions
when they simplify a concrete rendering workload.

## Device baseline

Calico requires Vulkan 1.4 so the renderer can use one set of core APIs
across platforms. This excludes older devices even when they support the
individual features we need. Revisit that tradeoff if a shipping target
requires an older version.

Presentation requires `VK_KHR_swapchain` and a queue family that supports
both graphics and presentation to the window surface. This lets swapchain
images use exclusive sharing without queue family ownership transfers.
On macOS, Calico requires [KosmicKrisp](../platforms/macos.md).

Device creation checks and enables dynamic rendering for the clear pass,
synchronization2 for barriers and queue submission, and timeline semaphores
for tracking frame slot reuse.

Check optional features and limits against each workload. An API version
alone cannot establish that a driver supports a particular bindless layout.
Verify the layout with a small rendering test on the target hardware.
