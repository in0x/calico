# 0001 — Use Vulkan as the renderer's programming model

**Status** — Accepted

## Context

Calico is a general-purpose 3D engine we're building incrementally. Learning
modern Vulkan is a goal in its own right. We want to be able to trace what the
CPU writes, what the GPU reads and when resources can safely be reused.
The M1 Pro MacBook Pro is an important development machine.

## Decision

Use Vulkan as the renderer's programming model, accessed through ash in Rust.
Introduce Vulkan-specific abstractions as concrete rendering examples reveal
which operations benefit from them.

## Consequences

We can use Vulkan's resource and synchronization model directly. We also take
responsibility for object lifetimes, memory management and synchronization.
On macOS we depend on a Vulkan implementation over Metal. We need to verify
features and limits on target drivers before relying on them.

## Revisit if

A target platform's Vulkan implementations cannot support an essential
rendering workload. Establish that limitation with a small test on the target
hardware before reconsidering the programming model.
