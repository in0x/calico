# Calico

Calico is a general-purpose 3D game engine in early development. We're building
the renderer incrementally in Rust to learn Vulkan and keep resource ownership,
data movement and synchronization easy to follow.

Today Calico opens a resizable SDL3 window, creates a Vulkan surface and logical
device, and prints the selected GPU, driver and queue family. It draws no frames yet.

## Build and run

You'll need a Rust toolchain supporting edition 2024, CMake and a native C
compiler. Cargo builds SDL3 from source. Running Calico requires a Vulkan loader
and a [compatible Vulkan 1.4 device](docs/architecture/vulkan.md).
On macOS, check the [KosmicKrisp paths](docs/platforms/macos.md) before launching.

```sh
cargo run --locked
```

Press Escape or close the window to quit. To check startup and shutdown in one
run, use the smoke test. It opens the window and queues a quit event after
Vulkan initialization.

```sh
cargo run --locked -- --smoke-test
```

See the [documentation index](docs/index.md) for technical guides and design decisions.
