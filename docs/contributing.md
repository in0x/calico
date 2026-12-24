# Documentation conventions

Start at the [documentation index](index.md). Keep the Markdown readable in a
checkout and use relative links between project files. No build step is needed.
Use `index.md` for documentation indexes and reserve `README.md` for the repository root.

## Where information belongs

| When a reader needs to know… | Put it here |
| --- | --- |
| What Calico does and how to run it | [Root README](../README.md) |
| Which principles and constraints guide implementation | A focused page under `architecture/`, `development/` or `platforms/` |
| What we intend to build and why | An [active plan](index.md#active-plans) under `plans/` |
| Why a local operation is safe or a particular order matters | A comment beside the code |

Use guides for high-level principles, decisions that affect multiple parts
of the system and reasoning that is hard to infer from the code. Skip
walkthroughs of control flow and lists of settings readers can see in the
source. For example, explain why graphics and presentation share a queue
family in the guide. Keep the reason for a local drop order beside the code.

## When making a change

- Update affected pages in the same change as the behavior they describe.
  Give each fact one authoritative home and link there from related pages.
- Add new pages to the relevant index. Link new topics from the documentation
  index and check that relative links still work after moves.
- Label proposals, experiments and unverified assumptions. For driver claims,
  distinguish what the source exposes from what ran on a particular GPU and driver.

## Working with plans

Before implementing a feature, check in a plan under `docs/plans/` and link it
under [Active plans](index.md#active-plans). Choose a scope and structure that
fit the work. A goal, the tradeoffs we discussed, open questions and a way to
verify the result are useful starting points.

Update the plan as we learn. Distinguish agreed design choices from open
questions and completed implementation. If an experiment changes the design,
record what changed our minds.

Once the implementation works, explain any lasting architectural choices,
constraints and evidence in the relevant guide. Create a page only when the
subject warrants one. Local reasoning can stay beside the code.

When work finishes or stops, remove the active link and move the plan to
`docs/plans/archive/` by default. Fix relative links after the move. Put this
notice directly below the title so readers arriving through search see it too.

> **Archived plan.** This is a historical record. It may differ from the
> implementation. Consult the current guides and code
> for current behavior. Checklists here are inactive.

Link to the relevant current guide from the archived plan when one exists.
