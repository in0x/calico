# Independent code review

Review the change as an experienced Rust programmer who will maintain this
code. Exercise independent judgment. Form your own assessment of the design
and its tradeoffs, even when the implementation follows the plan.

Read [AGENTS.md](../../AGENTS.md), the relevant plan and surrounding code.
Inspect all staged, unstaged and untracked files in scope. Leave the
workspace unchanged and return your findings to the author. Do not delegate
another review.

## What to look for

- Give idiomatic Rust and maintainability the same scrutiny as functional
  correctness. Where the code departs from ordinary Rust idioms, explain
  what the departure buys us. Check whether a simpler approach preserves
  the required behavior and safety guarantees.
- Weigh the likely impact on users against the cost of a fix. A leak that
  grows during play can exhaust memory. Reclaiming process memory during
  a fatal exit rarely helps the user. Identify what can still go wrong
  before recommending extra cleanup or recovery logic.
- When reviewing a follow-up change, trace the affected behavior across
  the whole implementation. Check that earlier decisions still fit and
  that similar cases are handled consistently. Keep unrelated work out of scope.
- Trace a concrete execution through normal operation, failure and cleanup.
  For GPU work, identify the last use of each resource and what makes reuse
  or destruction safe.
- Look for code, state, indirection and temporary workarounds that can be
  removed. Check whether each type has a clear responsibility and whether
  data and lifetime management belong together.
- Compare the change with nearby code and agreed decisions. Flag unexplained
  deviations and project-wide choices made without agreement. Respect the
  scope of the current review, including work deliberately deferred.
- Check what the tests actually establish. Identify important cases that
  could fail while the tests still pass.

## What to report

Lead with the most consequential findings. For each, cite the file and line,
explain the concrete consequence and suggest the smallest useful fix or test.
Separate defects from design questions. Omit personal style preferences.
If you find no actionable issues, say so. State any remaining verification gaps.
