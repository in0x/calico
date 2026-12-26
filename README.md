# Calico

Calico is a general-purpose 3D game engine in early development. We're building
the renderer incrementally in Rust to learn Vulkan and keep resource ownership,
data movement and synchronization easy to follow.

Calico presents a blue clear color in a resizable SDL3 window using Vulkan
dynamic rendering. It pauses rendering while minimized.

## Build and run

You'll need a Rust toolchain supporting edition 2024, CMake, a native C
compiler and [Slang with libclang](docs/development/dependencies.md#slang).
Cargo builds SDL3 from source. Running Calico requires a Vulkan loader
and a [compatible Vulkan 1.4 device](docs/architecture/vulkan.md).
On macOS, check the [KosmicKrisp paths](docs/platforms/macos.md) before launching.

```sh
cargo run --locked
```

Calico prefers three swapchain images by default. Use
`cargo run --locked -- --swapchain-images 2` to prefer two. Surface limits
and driver allocation determine the actual count.

Press Escape or close the window to quit. To test buffer allocation and
presentation across startup, resize, minimize, restore and shutdown, run

```sh
cargo run --locked -- --smoke-test
```

See the [documentation index](docs/index.md) for technical guides and active plans.
