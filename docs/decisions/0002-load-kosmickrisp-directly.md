# 0002 — Load KosmicKrisp directly on macOS

**Status** — Accepted

## Context

Calico needs to select KosmicKrisp consistently under Cargo, a debugger and
direct launches. Other Vulkan applications should keep their default driver.

## Decision

Use `VK_LUNARG_direct_driver_loading` in exclusive mode on macOS. Supply only
KosmicKrisp to the Vulkan loader and fail startup if it is unavailable.

## Alternatives considered

A command-line environment override is easy to omit. Re-executing Calico
with a modified environment handled direct launches but repeated startup
and complicated debugging.

## Consequences

Driver selection is local to the Vulkan instance. SDL and ash share the
standard loader, preserving access to validation layers. The loader must
support the extension and Calico must keep the [driver library](../platforms/macos.md)
loaded through instance destruction.

## Revisit if

A target macOS loader lacks the extension or the packaged driver cannot
expose the required entry point.
