# Documentation conventions

Start at the [documentation index](index.md). Keep the Markdown readable in a
checkout and use relative links between project files. No build step is needed.
Use `index.md` for documentation indexes and reserve `README.md` for the repository root.

## Where information belongs

| When a reader needs to know… | Put it here |
| --- | --- |
| What Calico does and how to run it | [Root README](../README.md) |
| How several pieces work together today | A focused page under `architecture/`, `development/` or `platforms/` |
| Why we committed to a consequential choice | A [decision record](decisions/index.md) |
| Why a local operation is safe or a particular order matters | A comment beside the code |

Prefer clear names and types. Skip comments that repeat the code and pages
that merely inventory functions. For example, explain the lifetime of the
window across Vulkan startup and teardown in the architecture guide. Explain
why a raw pointer remains valid beside the unsafe call.

## When making a change

- Update affected pages in the same change as the behavior they describe.
  Give each fact one authoritative home and link there from related pages.
- Add new pages to the relevant index. Link new topics from the documentation
  index and check that relative links still work after moves.
- Label proposals, experiments and unverified assumptions. For driver claims,
  distinguish what the source exposes from what ran on a particular GPU and driver.
- Keep temporary task lists and implementation plans out of the guide. Preserve
  lasting constraints or evidence where they'll inform future work.

## When to record a decision

Write an architecture decision record (ADR) once a choice is agreed and losing
its rationale would be costly. Choosing a renderer programming model qualifies.
A temporary dependency mismatch belongs in [build notes](development/dependencies.md)
with the condition for rechecking it.

Use the next four-digit number and a short descriptive slug, such as
`0001-use-vulkan.md`. Add the number, linked title and status to the
[decision index](decisions/index.md). Follow the [first record](decisions/0001-use-vulkan.md)
as an example.

- **Title and status** — name the choice and mark it **Accepted**.
- **Context** — describe the problem and constraints at the time.
- **Decision** — state what we agreed to.
- **Alternatives considered** — include only options actually discussed. Omit
  this section when there's no history to preserve.
- **Consequences** — explain what the choice enables and what it costs.
- **Revisit if** — identify evidence or changed constraints that would justify reconsideration.

Preserve accepted reasoning. When a new decision replaces an old one, link
back to the old record from the new one. Mark the old record **Superseded**
and link to its replacement in both the record and the index. Update the
living guide to describe the behavior as it changes.
