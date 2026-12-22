# Build dependencies

[Cargo.toml](../../Cargo.toml) selects the dependencies and [Cargo.lock](../../Cargo.lock)
records the resolved versions. See [Build and run](../../README.md) for prerequisites.

## Vulkan bindings

We patch `ash` 0.38 to [revision 262b731](https://github.com/ash-rs/ash/commit/262b731dca440eba411f2abd70cbfc3c7edec0d2)
for Vulkan 1.4 bindings (`0.38.0+1.4.352`). The patch also applies to compatible
transitive dependencies. The bindings match the
[API version Calico requests at startup](../architecture/vulkan.md).

The default `loaded` feature supports runtime loading. Calico uses SDL's
`vkGetInstanceProcAddr` to initialize ash so both use the same loader.

## SDL3

We enable `build-from-source-static` on `sdl3` 0.23.0. Cargo builds SDL 3.4.22
through `sdl3-sys` and CMake and links it statically. This saves developers a
separate SDL installation at the cost of a native build.

## When upgrading SDL3 or ash

We leave `sdl3/ash` disabled. Its `sdl3-sys` alias expects
`vk::AllocationCallbacks<'static>`, but our pinned ash defines that type
without a lifetime parameter. Recheck the alias when updating either dependency.
Until the types agree, keep Vulkan handle conversions at the
[SDL boundary](../../src/vulkan.rs).

## macOS driver library

Calico uses `libloading` on macOS to open the [KosmicKrisp dylib](../platforms/macos.md)
and resolve its Vulkan driver entry point.
