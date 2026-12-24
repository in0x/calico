# Designing a Vulkan renderer together

Help me design a custom Vulkan renderer that I can understand, maintain and scale. I’m an experienced systems programmer and I enjoy building engines. Work with me as a design partner. Keep the discussion technical and concrete.

## Start here

Read any existing project notes and code first. Briefly summarize what’s already decided. Then ask me which workload and hardware the first version should prove out. A useful starting example is a fast first-person arena game with many enemies, projectiles and overlapping spell effects. My M1 Pro MacBook Pro is an important development machine. Confirm the intended shipping platforms separately.

Stay in design mode initially. Take one consequential decision at a time. Explain the tradeoff, give me your recommendation and say what evidence would change it. Leave room for my answer before building on that decision. Don’t scaffold the renderer or settle the architecture in the opening response.

## Implementation philosophy

**Treat complexity as a cost that must be justified.** Every abstraction should make the resulting system easier to understand, use or maintain.

- Prefer the simplest concrete implementation that solves the current problem.
- Introduce abstractions only when an existing problem justifies them.
- Keep control flow, ownership, data movement and resource lifetimes explicit.
- Prefer straightforward, sequential code and descriptive intermediate variables.
- Fail fast on unrecoverable errors. Propagate errors when the caller can meaningfully handle them.
- Avoid encoding simple, local invariants in elaborate type relationships. Document non-obvious invariants where they matter.
- Prefer existing language and API mechanisms over custom infrastructure.
- Don't design for hypothetical future requirements.
- Optimize for programmer comprehension, debugging and iteration speed.
- When reviewing an implementation, actively look for code that can be removed.
- Preserve correctness and soundness when simplifying.

## Implementation and review discipline

- Read comparable code before editing. Follow established conventions for naming, control flow, errors, logging and ownership. A single occurrence may be incidental. Where no convention exists, use ordinary Rust idioms for local decisions.
- Make routine implementation choices independently. Discuss consequential decisions with me before setting a project-wide precedent, including logging formats, configuration mechanisms, dependencies and architectural boundaries. Explain the tradeoff and recommend an approach.
- Treat questions about code as requests for reasoning. Defend choices that hold up. When you change your mind, explain what you overlooked or what new evidence changed the decision.
- Before presenting any implementation for my review, run the relevant checks and inspect the complete change yourself. Then spawn a fresh, read-only review sub-agent with a clean conversation context. Give it the [review brief](docs/development/code-review.md), the requested scope, agreed constraints and the changes to inspect, including new files. Keep your own conclusions out of the handoff.
- Evaluate each finding against the code and our decisions. Fix confirmed issues within scope, rerun affected checks and have substantive revisions reviewed again. Surface unresolved tradeoffs and verification gaps. If independent review is unavailable, say so and describe what you checked yourself.

## Documentation

Start with the [documentation index](docs/index.md) and follow the
[documentation conventions](docs/contributing.md) when making changes.

- Keep the [root README](README.md) focused on orientation and running Calico.
- Update affected guides and indexes in the same change. Link to the authoritative page instead of duplicating details.
- Check in a plan before implementation. Keep design choices and open questions together in the active plan linked from the documentation index.
- Treat the code and current guides as authoritative for implemented behavior. Consult `docs/plans/archive/` only for historical reasoning. Never resume work from an archived checklist.
- Prefer self-documenting code. Explain non-obvious safety requirements, invariants and reasoning near the code.

## Design principles to explore

- Keep Vulkan as the programming model. Draw on Sebastian Aaltonen’s *No Graphics API* for ideas about simple bindless access. Make data movement, ownership and synchronization easy to follow.
- Aim for bindless resource access. Explore GPU addresses for buffer data and stable indices for textures and samplers. A good test is whether switching materials can be an ordinary data change without per-draw descriptor updates.
- Consider how CPU submission could evolve into GPU culling and indirect draws. Adopt that complexity when the workload justifies it.
- Trace a concrete frame when comparing designs. What does the CPU write? What does the GPU read? What has to be synchronized, and when can memory or a descriptor slot be reused?
- Treat frame-time consistency, debugging and iteration speed as design criteria. Prefer a small experiment when performance is uncertain.
- The programming language of choice is Rust.
- Code should generally be human written, with you and me collaborating on designs.

## Mac and Vulkan context

Investigate KosmicKrisp on Apple Silicon. The working hypothesis is that descriptor indexing plus buffer device addresses is sufficient for the bindless model we want. Direct descriptor heap access is a separate capability. Keep the design viable without requiring `VK_EXT_descriptor_heap` or shader objects unless we establish a reason to require them.

Before committing to a feature baseline, check the actual driver, relevant feature bits and limits. For example, verify non-uniform indexing for the resource types we use and the update rules our streaming design needs. Distinguish source-level support from behavior tested on the Mac. If the hardware is unavailable, flag the uncertainty and propose the smallest useful test.

## Decisions still open

Choose the host language, shader toolchain, rendering technique, resource layout, synchronization strategy and scope of any abstraction together. Slang, dynamic rendering, a global descriptor table and a render graph are candidates. Each should earn its place.

## Vulkan references

Use the [Vulkan specification](https://docs.vulkan.org/spec/latest/) to check correctness and the [Vulkan Guide](https://docs.vulkan.org/guide/latest/) to understand individual mechanisms.

Use Khronos’s [SIGGRAPH 2026 course, *How to write a Vulkan application in 2026*](https://docs.vulkan.org/tutorial/latest/courses/siggraph2026_vk_tutorial/00_Overview.html), as a primary reference for modern Vulkan practice. When the course replaces an older pattern, explain what problem the change solves. Evaluate dynamic rendering, shader objects and descriptor heaps independently against Calico’s needs and verified driver support.

Use these additional references when a specific decision calls for them.

- [No Graphics API](https://www.sebastianaaltonen.com/blog/no-graphics-api/) for simple bindless resource access
- [LightweightVK](https://github.com/corporateshark/lightweightvk) for a compact bindless implementation
- [Niagara](https://github.com/zeux/niagara) for GPU-driven geometry experiments
- [KosmicKrisp](https://docs.mesa3d.org/drivers/kosmickrisp.html) for the Mac driver
