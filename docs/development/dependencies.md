# Build dependencies

## Vulkan bindings

The [Cargo patch](../../Cargo.toml) gives Calico and compatible dependencies
the same [Vulkan 1.4](../architecture/vulkan.md) bindings. Before removing
the patch, check that the released ash version exposes the required APIs
and that crates exchanging Vulkan handles resolve to the same ash version.

The [gpu-allocator fork](https://github.com/in0x/gpu-allocator/commit/d1c8b97e16354aebe72ab931b23658ffd8a3e134)
adapts 0.28.0 to that ash revision. Each extension struct starts with an
empty `pNext` chain, so `TaggedStructure::push` can replace `push_next`.
Remove the allocator patch when an upstream release supports the same
bindings. Check with `cargo tree --locked -i ash` and the
[smoke test](../../README.md#build-and-run).

## SDL3

Building SDL3 statically adds a native build step but saves developers a
separate SDL installation.

Keep `sdl3/ash` disabled until its types match the pinned ash revision.
The `sdl3-sys` alias expects `vk::AllocationCallbacks<'static>`, while ash
defines that type without a lifetime parameter. Recheck the alias when
upgrading either dependency. Until then, keep Vulkan handle conversions
at the [SDL boundary](../../src/vulkan.rs).

## Slang

Building Calico requires libclang for bindgen and the Vulkan SDK's Slang
headers and matching shared library.
Set `VULKAN_SDK` to the SDK root containing `include/slang`, `lib` and `bin`.
The M1 Pro tests used SDK 1.4.309.0 with Slang 2025.6.1.

Run `cargo test --locked shader::` to compile the triangle in process,
compare Rust layouts with Slang reflection and validate both stages
without a GPU. These tests also need `spirv-val`
on `PATH` with Vulkan 1.4 support.

Both Calico and its tests load Slang at runtime. On macOS, if the SDK
libraries aren't installed in `/usr/local/lib`, point the process at the SDK copy.

```sh
DYLD_LIBRARY_PATH="$VULKAN_SDK/lib" cargo run --locked
DYLD_LIBRARY_PATH="$VULKAN_SDK/lib" cargo test --locked shader::
```
