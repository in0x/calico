# Vulkan on macOS

Calico requires [KosmicKrisp](https://docs.mesa3d.org/drivers/kosmickrisp.html).
The development build uses these paths.

| Component | Path |
| --- | --- |
| Vulkan loader | `/usr/local/lib/libvulkan.1.dylib` |
| KosmicKrisp driver | `$HOME/VulkanSDK/KosmicKrisp-1.4.370.0/lib/libvulkan_kosmickrisp.dylib` |

## Driver selection

SDL loads the Vulkan loader. During [instance creation](../../src/vulkan.rs),
Calico opens the driver library and passes its `vk_icdGetInstanceProcAddr`
to the loader through [VK_LUNARG_direct_driver_loading](https://docs.vulkan.org/refpages/latest/refpages/source/VK_LUNARG_direct_driver_loading.html).
Exclusive mode restricts this instance to KosmicKrisp. Calico also verifies
the driver ID during [device selection](../architecture/vulkan.md).

No KosmicKrisp manifest or shell configuration is required. The
[direct loading decision](../decisions/0002-load-kosmickrisp-directly.md)
explains why we keep the system loader.

## Verification

Run the [smoke test](../../README.md) and check for `driver "KosmicKrisp"`.
On the M1 Pro, the release build selected KosmicKrisp even when
`vulkaninfo --summary` reported MoltenVK in the same environment.
A missing driver library caused startup to fail with its expected path.

Bundling the driver library is planned. The executable still depends on the
development installation above.
