# 0003 — Require Vulkan 1.4

**Status** — Accepted

## Context

KosmicKrisp reports Vulkan 1.4.370 on the M1 Pro. We want to use modern core
Vulkan APIs and have no confirmed shipping target that requires an older version.

## Decision

Request Vulkan 1.4 at instance creation and require physical devices to
support at least Vulkan 1.4.

## Consequences

We can use a single core API baseline. Devices limited to Vulkan 1.2 or 1.3
are excluded even if they support the bindless features we want. We still
need to query and enable the individual features used by the renderer.

## Revisit if

A shipping target requires an older Vulkan version.
