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
synchronization2 for barriers and queue submission, timeline semaphores
for tracking frame slot reuse and buffer device addresses for vertex pulling.

Check optional features and limits against each workload. An API version
alone cannot establish that a driver supports a particular bindless layout.
Verify the layout with a small rendering test on the target hardware.

## Buffer memory

The graphics device owns one [gpu-allocator](../development/dependencies.md#vulkan-bindings)
allocator. It requests address-capable memory blocks so a vertex buffer
can share a block with other buffers. Each [buffer](../../src/vulkan/buffer.rs)
keeps its allocation until the caller has finished all GPU use and destroys
the buffer. Returning the allocation makes its range available for reuse.
The allocator can retain the backing block until device teardown.

## Frame lifetime

A frame slot supplies reusable command buffers. The caller can record
and submit work through the graphics queue before acquiring an image.
Each successful submission advances the queue timeline and records the
slot's last use. Reuse waits for that value even if acquisition was skipped.

Call `wait_for_frame_slot` before polling input so time spent waiting for
the GPU does not age the input sample. Only a successful wait clears the
slot's last use. `begin_frame` checks this before resetting the pool.

A `PresentationFrame` borrows the swapchain and identifies the acquired
image and its synchronization handles. It leaves the slot and queue free
for further recording and submission. Presenting consumes it.

Each slot owns an acquisition semaphore. Each swapchain image owns a
render-finished semaphore because graphics completion alone cannot prove
that presentation consumed its wait. Waiting for reacquisition of the
same image orders the next signal after that wait.

## Diagnosing GPU stalls

A frame slot wait reports elapsed time, slot index, required graphics
timeline value, completed value and latest submission after each one-second
timeout. The first timeout establishes a baseline. Each observed advance
restarts the timer. All builds panic if the timeline stays below the required
value without advancing for five seconds. Normal
unwinding preserves panic diagnostics but may block in `vkDeviceWaitIdle`
during teardown if the GPU is still stalled.

This detects a stalled timeline only when the driver returns control.
It cannot interrupt a blocked driver call, including device idle during
resize or shutdown.
