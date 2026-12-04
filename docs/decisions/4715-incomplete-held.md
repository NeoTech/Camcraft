## #4715 - An incomplete kernel operation is shown and held at the post

**What was decided.** A level of the kernel 2D Pocket with a named gap (a
break of the Offset rings spiral, #3933) keeps its plan. One note names the
gap: the reason, the place and the Z level (the text of the former error).
The generator reads the note into the new verifier warning
`Warning::PlanIncomplete { at, gaps, x_mm, y_mm, z_mm, cause }`
(`cause`: `spiral_break` or `not_as_asked`). The warning holds the post
(`blocks_post`), so the post refuses the operation by name
(`P: incomplete: the offset spiral breaks at (x, y) at Z z ...`). The
warning rides the cache: undo, the project file, the operation page, the
tree badge and MCP `verify` (kind `plan_incomplete`) carry it with no new
command and no new field.

**Why.** The maintainer's decision on #3933: "incomplete", not a status
note and not a refusal. AGENTS.md Prime Directive: "mark it incomplete; do
not emit a toolpath that is subtly wrong". A warning that blocks the post is
the existing "shown and held" state of the app. The note carries the data
from the generator to the warnings, as the strategy fallback (#3035) and the
entry warnings (#3884) do: the path is the only value that flows from the
generator arm to the warning stage.

**Considered and dropped.**
- A new `OpStatus::Incomplete` or a flag on the `Toolpath` component: a new
  schema field and a project file change, for a state that a blocking
  warning already gives.
- A return value with the gaps beside the path: the pocket arm of the
  generator and its warning stage are far apart in `run_job_arms`, and the
  path is the value that joins them.
- An uncut area gap (`KERNEL_POCKET_INCOMPLETE`) stays a refusal. It leaves
  material, and the issue is about the named gaps. It is checked before the
  named gap, so a level with both is refused.

**Cost to change later.** The variant name `plan_incomplete` and the cause
names are a file format (the cached warnings). The note text is read back by
`machining2d::read_held`; a change of the format changes the two together
(`kernel_held.rs`, pinned by its unit test).
