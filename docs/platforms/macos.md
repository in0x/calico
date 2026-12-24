# Vulkan on macOS

Calico requires [KosmicKrisp](https://docs.mesa3d.org/drivers/kosmickrisp.html).
The development build uses these paths.

| Component | Path |
| --- | --- |
| Vulkan loader | `/usr/local/lib/libvulkan.1.dylib` |
| KosmicKrisp driver | `$HOME/VulkanSDK/KosmicKrisp-1.4.370.0/lib/libvulkan_kosmickrisp.dylib` |

## Driver selection

Calico requires a loader that supports
[VK_LUNARG_direct_driver_loading](https://docs.vulkan.org/refpages/latest/refpages/source/VK_LUNARG_direct_driver_loading.html).
Exclusive mode keeps driver selection local to Calico across Cargo, debugger
and direct launches. Other applications keep their default driver. No shell
override or KosmicKrisp manifest is needed.

SDL and ash must share the same Vulkan loader so SDL can create a surface
for the instance created through ash. Using the system loader also preserves
access to validation layers.

## Verification

Run the [smoke test](../../README.md#build-and-run) and check for
`driver "KosmicKrisp"`. On the M1 Pro, Calico selected KosmicKrisp even when
`vulkaninfo --summary` reported MoltenVK in the same environment.
