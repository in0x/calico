# Independent code review

Review the implementation as a fresh reader. Read [AGENTS.md](../../AGENTS.md),
the relevant plan and surrounding code. Inspect the complete change, including
staged, unstaged and untracked files in scope. Leave the workspace unchanged
and return your findings to the author. Do not delegate another review.

## What to look for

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
