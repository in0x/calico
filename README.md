# Calico

Calico is a general-purpose 3D game engine in early development. We're building
the renderer incrementally in Rust to learn Vulkan and keep resource ownership,
data movement and synchronization easy to follow.

Today Calico opens a resizable SDL3 window, creates a Vulkan swapchain
and rebuilds it on resize. It draws no frames yet.

## Build and run

You'll need a Rust toolchain supporting edition 2024, CMake and a native C
compiler. Cargo builds SDL3 from source. Running Calico requires a Vulkan loader
and a [compatible Vulkan 1.4 device](docs/architecture/vulkan.md).
On macOS, check the [KosmicKrisp paths](docs/platforms/macos.md) before launching.

```sh
cargo run --locked
```

Calico prefers three swapchain images by default. Use
`cargo run --locked -- --swapchain-images 2` to prefer two. Surface limits
and driver allocation determine the actual count.

Press Escape or close the window to quit. To test startup, resize and
shutdown automatically, run

```sh
cargo run --locked -- --smoke-test
```

See the [documentation index](docs/index.md) for technical guides and active plans.
