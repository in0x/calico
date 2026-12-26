# First textured meshes

**Active plan** — Draw a cube and a square pyramid side by side on
the M1 Pro using KosmicKrisp. Use one pipeline, one descriptor set and two
indexed draws. Change the texture and sampler independently through draw data.

Keep the two-object assumption in the test scene. A game level should be
able to supply a varying number of draws through the same rendering path.

## Design discussions

Take one topic per chat, starting with the first unchecked item. Check off
a topic when we agree on the design and record the reasoning below. The
[checkpoints](#checkpoints) describe how we'll test the implementation.

- [x] **1. [Swapchain configuration](#swapchain-configuration) and [blocking recreation](#swapchain-teardown)**
- [x] **2. [Semaphore ownership](#submission-completion) and [presentation completion](#swapchain-teardown)**
- [x] **[Command buffer allocation and reuse](#command-buffer-reuse)**
- [x] **3. [GPU memory](#gpu-memory)** — Use `gpu-allocator` with a pinned
  fork for ash compatibility.
- [x] **4. [Upload architecture](#upload-architecture)** — Prefer a dedicated
  transfer queue with explicit ownership transfers. Fall back to graphics.
- [x] **5. [Shader toolchain](#shader-toolchain)** — Call Slang from Rust
  and check derived Rust layouts against Slang reflection.
- [x] **6. [Graphics pipeline](#graphics-pipeline)** — Use dynamic rendering
  and let each pass choose its pipeline state and attachments.
- [x] **7. [Geometry](#geometry-and-draw-data)** — Pack both meshes into
  shared buffers with 20-byte vertices and mesh-local `u16` indices.
- [x] **8. [Bindless texturing](#textures-and-samplers)** — Allocate one
  fixed-capacity set and populate only the slots the scene uses.

## Checkpoints

**Checkpoint 1 implemented on `first-textured-meshes`.** Continue on this
feature branch in reviewable increments. We may squash commits before merging.

The [clear pass](../../src/clear.rs) runs on the M1 Pro with KosmicKrisp.
The [smoke test](../../README.md#build-and-run) presented four frames at
2560×1440, four at 1600×1200 and four more after minimize and restore.
Vulkan validation reported no errors with either image count preference.
Both produced three `B8G8R8A8_SRGB` images. An API trace showed ten timeline
waits across twelve submissions. Captures from all three stages showed a
uniform blue clear. These runs did not exercise out-of-date or suboptimal
results or resolve the [presentation completion risk](#swapchain-teardown).

**Checkpoint 2 in progress.** The [triangle shaders](../../shaders/triangle.slang)
compile through the [Rust Slang bindings](#shader-toolchain). The
[Rust layouts](#layout-verification) match Slang reflection and both stages
pass SPIR-V validation. The [buffer smoke test](#gpu-memory) passes.
The renderer still presents the clear pass.

**Next step.** [Stage and upload](#upload-architecture) the triangle's
vertices and indices. Verify copy synchronization and staging retirement
before drawing.

1. **Present a clear color.** Retain the selected device and queue information,
   create the [swapchain](#swapchain-configuration) and
   size per-image resources from the actual image count. Use
   [submission completion](#submission-completion)
   to reuse two frame slots and their [command pools](#command-buffer-reuse).
   Verify resize, minimize, restore and exit.
   - Coalesce pixel-size changes before recreating. While minimized or at
     zero pixel extent, keep polling SDL events and skip rendering.
     Recheck the extent on restore.
   - On out-of-date acquisition request recreation and skip the draw
     submission. Preserve timeline values for any work already submitted.
     On suboptimal acquisition finish the frame and request recreation.
   - On suboptimal or out-of-date presentation keep the submitted timeline
     value and request recreation before the next acquisition.
2. **Draw one indexed triangle.** Compile and validate vertex and fragment
   SPIR-V using the [shader toolchain](#shader-toolchain).
   Upload three position/UV vertices and three indices. Pass the vertex
   address and transform through push constants. Display UV as red and green
   to check [vertex pulling](#geometry-and-draw-data).
3. **Draw both meshes.** Replace the triangle with the packed geometry below.
   Add perspective, per-object transforms and depth testing. Rotate the
   objects to check face orientation, UV seams and hidden surfaces. Reverse
   draw order with the objects overlapping to check depth.
4. **Sample two textures.** Generate a checkerboard and stripes in memory.
   Upload both before first use and synchronize the copies with sampling.
   Populate [separate arrays](#textures-and-samplers) with
   both images and nearest and linear samplers. Keep these resources alive
   through the last draw. Bind the set once and push both indices per draw.

## Swapchain configuration

Start with FIFO for tear-free presentation on every surface. Keep mode
selection local to creation. Immediate permits tearing. Mailbox can replace
pending frames to reduce latency, but the M1 Pro KosmicKrisp surface queried
with `vulkaninfo` offered only FIFO and Immediate.

Prefer three images so we can render while one image is displayed and another
awaits presentation. Allow a preference of two to save memory. Clamp the
preference to the surface limits at each creation. A maximum of zero means
no explicit upper bound. The request is a minimum, so savings depend on the
driver. The M1 Pro query reported three for both limits. Revisit these
defaults if latency or frame pacing measurements warrant it.

## Submission completion

Use two frame slots so CPU preparation can overlap GPU execution. Keep the
slot count independent of the actual swapchain image count. Each slot owns
one binary acquisition semaphore. Each image owns one binary render-finished
semaphore because a completed graphics submission alone cannot tell us when
presentation has finished waiting on it.

On the graphics queue, signal an increasing 64-bit timeline semaphore
value at the end of each submission. Record it only after successful submission.
Reuse a slot or reclaim a resource when the timeline covers its last use.
Once all recorded uses have been submitted or discarded, retiring against
the latest submission is conservative.

[Wait for slot reuse](../architecture/vulkan.md#diagnosing-gpu-stalls)
before polling input. A timeout alone never permits pool reset. A temporary
M1 Pro test with host signals resumed after a delayed timeline advance.
With no signals, both debug and release builds reported the stall and panicked.

This avoids resetting a frame fence before a skipped submission.
[Uploads](#upload-submission) have a separate timeline. Track last use
on the relevant timeline and never compare values across timelines.

## Command buffer reuse

Give each frame slot one graphics command pool. Start with one recording
thread and one reusable primary command buffer per pool for the clear.
Pass the current command buffer to drawing code so it needs no frame index.

A slot can use more buffers from the same pool and submit them in several
batches. Track the latest successful submission using the slot. Before
reusing the slot, wait for that [timeline value](#submission-completion)
and reset the whole pool. This lets us reclaim all recording storage in
one step, at the cost of keeping early buffers until the last batch finishes.

The [caller](../../src/main.rs) controls command buffer recording and
submission independently of presentation. Wait on acquisition in
the first batch that uses the image and signal render completion in the
batch that prepares it for presentation.

A temporary M1 Pro test submitted an empty command buffer before acquisition
on each of 15 iterations and skipped acquisition on three. The trace showed
27 submissions and 12 presentations. Both pools alternated and each reuse
waited for the slot's last successful submission, including the three
iterations with no presentation. The normal clear uses one submission.

Keep pass order and submission points explicit while the sequence is easy
to follow. Revisit a frame graph if dependencies become hard to manage.
See [upload submission](#upload-submission) for upload pool ownership.

## Swapchain teardown

Between frames, stop acquiring, call `vkDeviceWaitIdle`, destroy the old
resources and create replacements using current surface capabilities. Use
the same wait at shutdown. Keeping one generation limits peak memory and
bookkeeping during repeated resizes, but the wait can stall unrelated work.

**Portability risk.** Once acquisition stops, we cannot use reacquisition
to establish presentation completion. The [Vulkan Guide](https://docs.vulkan.org/guide/latest/swapchain_semaphore_reuse.html)
explains why device idle gives no formal guarantee that presentation has
released every resource. Clean validation cannot prove this either.
Initially leave swapchain maintenance disabled. Presentation fences would
provide an explicit guarantee at the cost of tracking outstanding presents.
Revisit them if we need that guarantee or non-blocking recreation.

## GPU memory

Calico suballocates [buffer memory](../architecture/vulkan.md#buffer-memory)
with [the pinned gpu-allocator fork](../development/dependencies.md#vulkan-bindings).
Use the same allocator for images when adding depth and textures.

KosmicKrisp on the M1 Pro reported one memory type, both device-local
and host-visible. On discrete GPUs targeting Windows, device-local
memory may be inaccessible to the CPU.

The [smoke test](../../README.md#build-and-run) creates triangle-sized
index, vertex and staging buffers. On the M1 Pro, a Vulkan trace showed
all three bound to one 64 MiB block at offsets 0, 256 and 512 bytes.
The vertex address was nonzero and the staging allocation was mapped.
After releasing the buffers, the allocator reported no live allocations.
It freed the block before device destruction. This test submits no buffer
commands. Uploads and discrete GPU memory remain untested.

## Upload architecture

Stage all initial uploads on both unified and discrete memory. The CPU
writes vertices, indices and pixels into host-visible staging memory.
The GPU copies geometry into device-local buffers and pixels into
optimally tiled images.

This costs an extra geometry copy on the M1 Pro but lets us exercise
the same copy and synchronization path there that we need on discrete
GPUs. Revisit direct writes to mapped destination buffers if profiling
shows that the copies or temporary memory are significant.

### Staging lifetime

Choose the full set of uploads once per frame. For each nonempty batch,
calculate aligned offsets and the total size before recording commands,
then allocate one staging buffer for the batch. The static scene needs
only one batch before its first draw. For future streaming, cooked asset
metadata can supply the upload sizes up front.

Keep the buffer and its allocation until the upload timeline
covers the submission that reads them, then release both together.
All regions retire together, so we don't need a ring buffer or tracking
for individual ranges.

### Upload submission

Prefer a transfer-only family so hardware with a dedicated copy engine
can overlap uploads with rendering. [Queue mapping](https://docs.vulkan.org/guide/latest/queues.html)
is driver-dependent. Otherwise use the graphics queue itself. KosmicKrisp
on the M1 Pro reported one family with one graphics, compute and transfer
queue, so only the fallback can be tested there.

Give the uploader its own command pool for the selected family and its
own timeline semaphore in either case. Record each nonempty batch in a
separate primary command buffer, independently of pass recording and
swapchain acquisition. Submit it once and signal the upload timeline at
`ALL_COMMANDS`. Recycle recording storage only after its submissions
complete. Serialize host submissions to a shared queue even if recording
moves to separate threads.

### Resource readiness

Only publish resident resources to the renderer. The CPU checks upload
completion and the uploader establishes the dependencies needed for
graphics access before exposing new references. Until then, keep using
resident assets or omit the draw. Normal rendering never waits for an
unfinished upload. This also applies to references in GPU draw data.

### Synchronization and ownership

The uploader owns initialization through the transition to the intended
use. Flush non-coherent staging writes before submission. Transition new
texture images from `UNDEFINED` to `TRANSFER_DST_OPTIMAL` before copying.
Use exclusive sharing for the destinations. Make `COPY` / `TRANSFER_WRITE`
visible to the following consumers with synchronization2.

| Resource | Destination stage | Destination access |
| --- | --- | --- |
| Vertex buffer | `VERTEX_SHADER` | `SHADER_STORAGE_READ` |
| Index buffer | `INDEX_INPUT` | `INDEX_READ` |
| Texture | `FRAGMENT_SHADER` | `SHADER_SAMPLED_READ` |

**Shared queue.** End the upload command buffer with barriers to the
consumer scopes above. Transition textures from `TRANSFER_DST_OPTIMAL`
to `SHADER_READ_ONLY_OPTIMAL`. Publish once the CPU observes upload
completion. No ownership transfer or semaphore wait is needed.

**Separate families.** Transfer ownership once for each immutable resource.
The uploader handles both halves of the [Vulkan ownership transfer](https://docs.vulkan.org/spec/latest/chapters/synchronization.html#synchronization-queue-transfers).

1. End the transfer batch with release barriers from the copy scope to
   `NONE` with zero destination access.
2. Once the CPU observes the upload timeline value, submit matching
   acquire barriers on the graphics queue before publishing references.
   Wait on that already reached value at `ALL_COMMANDS` to establish the
   device dependency. Use `NONE` with zero source access and the consumer
   scopes above. Both halves specify the same transfer-to-graphics family
   indices, resource ranges and, for textures, the same layout transition
   as the shared queue path.
3. After successful acquire submission, publish for later submissions on
   that graphics queue. Track the acquire command buffer on the graphics
   timeline. Render passes need no first-use checks.

Verify both paths with synchronization validation on hardware exposing
a transfer-only family. Force the fallback for comparison. Delay publication
for a frame and check that no draw references the pending batch. Check
that skipped acquisition leaves upload retirement intact.

## Shader toolchain

Use Slang for the first meshes. A typed `Vertex*` lets the vertex shader
index directly into the mesh using the address in the push constants.

The [compiler](../../src/shader.rs) calls
[shader-slang](https://docs.rs/crate/shader-slang/0.1.0) in process.
The wrapper loads modules by name. Callers decide when to compile.
The [shader tests](../development/dependencies.md#slang)
check compiler diagnostics, reject swapped stages and run `spirv-val`
for Vulkan 1.4 with scalar block layout enabled.

On the M1 Pro, disassembly showed SPIR-V 1.6 with `main` in each module.
The vertex stage uses `VertexIndex` directly and passes UV at location 0.
Validation failed without scalar block layout. KosmicKrisp reported
support for that layout. Shader execution remains untested.

### Layout verification

Keep the [Rust](../../src/mesh.rs) and [Slang](../../shaders/triangle.slang)
definitions handwritten. The [`ShaderLayout` derive](../../crates/shader-layout-derive/src/lib.rs)
gets field names, types and offsets from each `#[repr(C)]` struct.
Callers pass the expected push constant layout to `compile_graphics` as
`&Layout`, so they can select a layout at runtime. For the triangle,
the [validator](../../src/shader/layout.rs) compares `&Draw::LAYOUT` with
the linked block and follows `DeviceAddress<Vertex>` to the vertex layout.
This catches changes on either side without a separate field list.

The triangle's 72-byte block has the vertex address at byte 0 and a row-major
4×4 transform at byte 8. The vertex stride is 20 bytes, with position at
byte 0 and UV at byte 12. The check compares fields by name, type, offset
and size, including struct size and stride, matrix dimensions and storage order.
The [shader tests](../development/dependencies.md#slang) verify diagnostics
for UV moving to byte 16, an integer signedness mismatch and a column-major
matrix with unchanged dimensions.

## Graphics pipeline

Use dynamic rendering. Specify attachment formats at pipeline creation
and supply image views when recording the pass. Both meshes share one
graphics pipeline. Keep settings configurable per pass using Vulkan's
existing structs.

For this pass, render directly to the swapchain, preferring
`B8G8R8A8_SRGB` with `SRGB_NONLINEAR`. Give each frame slot its own
`D32_SFLOAT` image so overlapping frames can write depth independently.
Clear depth to 1.0, compare with `LESS` and enable depth writes.

Draw opaque triangle lists with back-face culling, blending disabled
and one sample per pixel. Set viewport and scissor dynamically so an
extent change alone doesn't require a new pipeline.

## Geometry and draw data

For this prototype, interleave position (`float3`) and UV (`float2`) in
each vertex. Enable scalar block layout for the 20-byte stride verified
by the [Slang probe](#shader-toolchain). Keep the vertex layout in the
shader and its matching Rust type, the index type at index buffer binding,
and the packing decisions in geometry preparation.

Pack both meshes into one vertex buffer and one index buffer. Use local
`u16` indices so each mesh can use the full 16-bit range regardless of
its offset in the vertex buffer. Duplicate vertices at face boundaries
so each face has independent UVs. The pyramid has four triangular sides
and a square base.

| Mesh | Vertices | Local indices | firstIndex | indexCount |
| --- | ---: | --- | ---: | ---: |
| Cube | 24 | 0–23 | 0 | 36 |
| Pyramid | 16 | 0–15 | 36 | 18 |

Store each mesh's first vertex address, first index and index count. Add the
aligned byte offset to the vertex buffer address once. Bind the index buffer
once at offset zero with `UINT16`. For each draw push the mesh's vertex
address, model-view-projection matrix,
image index and sampler index, then issue one indexed draw with
`vertexOffset = 0` and `instanceCount = 1`.

Fetch attributes in the vertex shader using `VertexIndex`. A mesh address
works for dedicated and shared buffers without rebinding vertex buffers per
mesh as Lightsong did. Indexed draws retain hardware reuse of vertex work
that manual index fetch in a non-indexed draw would lose. Match CPU and
shader layout, stride and alignment. Keep the addressed range valid through
[submission completion](#submission-completion). Reassess fixed-function
fetch if address support is missing or measurements show a significant cost.

## Textures and samplers

Use separate sampled image and sampler arrays in one persistent set.
Lightsong could change images by index but needed a descriptor update to
change its single sampler. Separate indices let us change either through
draw data. Combined descriptors would repeat image references across
sampling configurations. Per-frame sets would need each change copied
to every set.

Use unsized arrays in Slang so capacities can be configured at startup.
Check per-stage, set and aggregate resource limits before creating the
layout. Use smaller capacities where needed.

| Set | Binding | Fragment shader resource | Default capacity |
| --- | --- | --- | ---: |
| 0 | 0 | `SAMPLED_IMAGE` | 65,536 |
| 0 | 1 | `SAMPLER` | 256 |

Size the pool and set for the full capacities up front to avoid growing
the table and migrating slots. Texture storage is separate. Inspection of
the installed KosmicKrisp driver showed a 64-byte stride for both types,
or about 4 MiB total before overhead. Physical residency was not measured.

Enable `runtimeDescriptorArray`, `descriptorBindingPartiallyBound` and
`shaderSampledImageArrayDynamicIndexing`. Set `PARTIALLY_BOUND` on both
bindings. KosmicKrisp reported all three features on the M1 Pro. Sampling
through this layout remains untested.

Once the [uploader publishes](#resource-readiness) both textures, write
their views in `SHADER_READ_ONLY_OPTIMAL` and the nearest and linear
samplers into slots 0 and 1 of their respective arrays. Bind the set once
before drawing. Each draw pushes two independent indices, keeping them
dynamically uniform. Only index populated slots.

For later streaming experiments, verify
the [descriptor update rules](https://docs.vulkan.org/refpages/latest/refpages/source/VkDescriptorBindingFlagBits.html)
and driver behavior before populating unused slots while unrelated draws
are in flight. Reconsider per-frame sets or combined descriptors if updates
prove unreliable or measurements favor them.

### Texture lifetime

For future recycling, give each GPU texture a stable slot. The renderer or
streaming system chooses the resolution, so two versions can coexist without
a GPU lookup from asset ID to slot. On release, stop issuing new references.
Keep the image, view, memory and slot intact until all uses complete, then
reclaim them together. Capacity must cover live and retired textures. A stale
index can select an unrelated texture after reuse. Revisit indirection if
updating persistent GPU material references becomes a streaming bottleneck.

## Acceptance

- Check device features and limits as each checkpoint needs them. Run with
  Vulkan validation and verify clean rendering and shutdown on the M1 Pro.
- As a separate check, add another transformed copy of a mesh by changing
  scene data alone. The recording and submission code should stay unchanged.
- Swap only the two image indices. The patterns must trade places while
  geometry, UVs and descriptor contents stay fixed.
- Change only one sampler index on a magnified pattern. Only that object's
  filtering should change. Neither test requires a descriptor write or rebind.

This proves per-draw selection. Leave instancing, non-uniform indexing within
a draw, live descriptor updates and [slot recycling](#texture-lifetime)
for separate experiments.
