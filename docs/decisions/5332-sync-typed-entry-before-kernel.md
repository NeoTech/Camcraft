## #5332 - Sync of main into side/path-kernel: the typed entry point is checked before the kernel plans the 2D Pocket

**What was decided.** In the merge of `main` (8f7ef34de) into
`side/path-kernel` (e6dbd802c), `run_job_arms` in
`crates/app/src/operation/generate.rs` had a conflict after
`pp.validate()?`. `main` added the typed entry point of #1449
(`predrilled_typed::with_typed` and `clear_of_avoid`). The side branch added
the path-kernel branch of the 2D Pocket (`if kernel { ... }`). The merge puts
`main`'s two calls first, then the kernel branch. Thus both planners get the
same list of holes, and a typed point inside a keep-out is refused before
either planner runs.

**Why.** The two sides did not change the same logic: `main` adds a check and
one more hole to a list, the side branch adds a consumer of that list. With
the kernel branch first, the kernel would plan without the typed point and
without the keep-out refusal, and give no word about it (a silent difference,
Prime Directive). With the checks first, the refusal happens when the
operation is computed, as **Validate early** asks.

**Dropped.** The kernel branch first (silent loss of the typed point on the
kernel path). An ASK to the maintainer (not needed: no same-logic change).

**Cost to change.** Low: two blocks change places in one function.

In `crates/ui/src/egui_app/panes/status_bar.rs` both sides added new code at
the end of the file (the side branch's `experimental_label`, `main`'s click
test of the status message). The merge keeps both.

**Addendum (review of #5702, d28db66b9).** The merge put `with_typed` and
`clear_of_avoid` before the kernel branch, but `deep_enough` (the depth
refusal of a typed hole that ends above the deepest cut) stayed on the old
planner's route only. The kernel branch now calls `deep_enough` on its path
before it returns, as the old planner does. Pin:
`pocket_pass_start::kernel_route::kernel_route_refuses_a_typed_hole_above_the_deepest_cut`
(both engines refuse with the numbers). Dropped: a depth check inside the
kernel planner (its entry filter already skips a shallow hole; the refusal
belongs to the app, where the old route has it).
