## #5332 - Sync of main into side/path-kernel (2026-12-08): the fold key of the center-cut plunge and the Checks class of the kernel warnings

**What was decided.** In the merge of `main` (bbc7a0c67) into
`side/path-kernel` (748383c66):

- `fold_warnings_located` in `crates/ui/src/operations.rs`: both sides added
  a new warning kind with the fold key 231 (`main`: `CenterCutPlunge`,
  #5681; side: `PlanIncomplete`, #4715). The merge keeps the side's keys
  (231 `PlanIncomplete`, 232 `KernelExperimental`) and gives
  `CenterCutPlunge` the next free key, 233. The new test
  `center_cut_plunge_and_plan_incomplete_keep_their_own_groups` pins it.
- `class` in `crates/ui/src/egui_app/issues_card/check_class.rs` (new on
  `main`, #5504): its exhaustive match must place the side's two kinds. Both
  hold the post (`Warning::blocks_post`), and no collision law owns them,
  so both are `CheckClass::Unjudged`: no check may pass for their
  operation. `every_kind` gets one sample of each, so the existing pin
  `every_warning_that_stops_the_post_belongs_to_a_check` covers them.

The `starts()` conflict in `crates/pathkernel/src/order/stage.rs` is the
maintainer's decision on #5332 (side version kept); it is recorded in
`docs/decisions/4324-order-near-vertex-start.md`.

**Why.** One key for two kinds folds a center-cut plunge and a kernel gap
into one line with one first move: the second kind's own place and text
are lost (a hidden diagnostic). The side's keys are older on its branch and
its tests name them. For the Checks class, `Advisory` is wrong (both hold the
post, and the pin demands the split); `Collision` and `Fixture` would put
them under a row whose law did not find them. `Unjudged` is the stricter
reading: the operation's checks do not pass while the plan is incomplete
or experimental.

**Dropped.** Renumbering the side's kinds to give `main`'s key 231 to
`CenterCutPlunge` (moves two kinds instead of one). `Collision` for
`PlanIncomplete` (no collision was found). An ASK (neither is a change of
the same logic on both sides: each side added one new arm).

**Cost to change.** Low: one key number and one match arm.
