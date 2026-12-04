## #4879 - Each kernel path is experimental and its post is held

**What was decided.** Each path that the path kernel plans gets the new
verifier warning `Warning::KernelExperimental { at }` (`at`: the first
cut). The generate stage adds it in `run_job_on` when the engine is
`PlannerEngine::New`. That is the one place that every kernel kind passes,
so a later kind gets the mark with no new code. The warning holds the post
(`blocks_post`). The posts read the cached warnings, so each route refuses
the operation by name. These routes are:

- the app post (`posting::post_script`, `post_setup`);
- the mount and per-operation posts (`post_mounts*`, `post_per_op*`);
- the script `post` verb and the CLI, which use them through `api::v_post`;
- the MCP `post` tool (`api::v_post`).

The refusal reads `<op>: experimental: the path kernel planned this path
(CAMCRAFT_PLANNER names this operation kind) - ...`. It names the
operation and the setting, and it tells the user how to post the operation
from the present planner. MCP `verify` gives the kind `kernel_experimental`.
The operation page and the tree badge show it as each other warning. The
status line shows `Experimental: N (post held)`, and its hover text names
the operations (`operation::experimental_ops`).

The pin `kernel_route_pocket_generates_verifies_and_posts` (#3752) is
reversed. It is now `kernel_route_pocket_generates_verifies_and_is_held_at_the_post`.
The #4715 pin of a complete spiral is now held as experimental, and the
experimental mark is its only blocking warning.

**Why.** Decision 4882, D2 and D3: a kernel path can be shown and
simulated. It cannot be posted before the switch PR of its kind. This
reuses the #4715 route ("shown and held" by a blocking warning). That
route already covers each post route, the project file, undo, the
operation page, the tree badge and MCP `verify`. It needs no new command,
no new schema field and no change in the post crate.

**Considered and dropped.**
- A check of the process setting in each post entry. The tests give the
  engine directly and never set the variable (#4055), so such a check
  would not hold their paths. A project saved under the kernel and opened
  in a process without the setting would post. The mark must ride the
  cached path.
- Read `KERNEL_POCKET_NOTE` from the path notes. It is specific to the 2D
  Pocket, and each new kind would need its own note.
- A per-kind exception list ("this kind left the hold"). An operation
  leaves the hold with its switch PR, so that PR removes the warning for
  its kind. No kind has a switch now.

**Cost to change later.** Small. The warning is one variant with four
exhaustive arms (MCP `verify`, the NC sim checks, the warned moves, the
operation page). A switch PR stops the push in `run_job_on` for its kind.
The project file keeps the warning in the cache. An older build cannot
read a cache with the new variant. This is the same as for each other new
warning.
