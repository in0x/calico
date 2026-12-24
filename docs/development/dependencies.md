# Build dependencies

## Vulkan bindings

The [Cargo patch](../../Cargo.toml) gives Calico and compatible dependencies
the same [Vulkan 1.4](../architecture/vulkan.md) bindings. Before removing
the patch, check that the released ash version exposes the required APIs
and that crates exchanging Vulkan handles resolve to the same ash version.

## SDL3

Building SDL3 statically adds a native build step but saves developers a
separate SDL installation.

Keep `sdl3/ash` disabled until its types match the pinned ash revision.
The `sdl3-sys` alias expects `vk::AllocationCallbacks<'static>`, while ash
defines that type without a lifetime parameter. Recheck the alias when
upgrading either dependency. Until then, keep Vulkan handle conversions
at the [SDL boundary](../../src/vulkan.rs).
