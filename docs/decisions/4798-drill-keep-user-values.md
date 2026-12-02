## #4798 - Drilling keeps the user's peck, dwell and through depth

**What was decided**

One rule for the drilling kernels: a value that the user enters is used as
entered, or the kernel refuses it by name. The bundle has two members
(#4756, #4757) and five audit findings (F2, F3, F7, F4, F6 of #4653).

- **Peck (F2, F3).** `drilling::hole::peck_step` is the one rule for the mill
  kernel (`cycle.rs`) and the radial kernel (`cross.rs`). A peck above 0 is
  the step. The 0.25 d floor applies only to the Auto rule (a peck of 0 or
  less). The existing peck budget (4096 pecks) still refuses a step that is
  too small for the travel.
- **Radial dwell (F7).** The radial chain has no `Cycle` record and the CL
  has no dwell move, so no post can write a dwell for a cross hole.
  `cross_drill` refuses a dwell above 0 by name. The command door
  (`OpParams::dwell_refusal`) gives the same refusal at `CreateOperation`
  and `EditOperationParams`, so the user sees it before generation.
- **Radial through depth (F4).** `CrossParams` has the fields
  `through_clear` and `break_through_from`. The radial kernel calls
  `through_tip_run`, the rule of the mill kernel (#2441). The operation's
  `break_through` and `break_through_from` now apply to cross holes. The
  flute reach check (`drill_reach::cross_reach`) reads the same run, so the
  check and the chain agree.
- **Short through hole (F6).** `axial_warnings` gives the rest warning
  (`Warning::Envelope`) when a cycle stops above the modeled floor. This
  now includes a through hole with a depth override.

**Why**

The posted value was not the entered value, and there was no diagnostic
(Prime Directive: correct, or refused with a diagnostic). One shared rule
for each value closes the class in the two kernels.

**Considered and dropped**

- *Refuse an entered peck below 0.25 d.* Dropped. A small peck is a legal
  user choice (a gummy material, a small drill). The peck budget already
  refuses an unusable plan.
- *Post the radial dwell as a dwell move or a `Cycle` record.* Dropped for
  this fix. It needs a new CL move kind or radial cycle words in each post.
  That is new post behaviour (a `feat`), not a fix. The refusal is the safe
  state until then.
- *Keep the radial through depth at `THROUGH_CLEAR` and add only a
  warning.* Dropped. The issue asks for the shared rule, and the mill
  kernel already runs the full diameter through.
- *Warn on a through hole whose tip only reaches the far face
  (`break_through_from: Tip`, clearance 0).* Dropped. The user selected
  that depth. The warning is for a bottom above the far face.

**Structure**

`cross.rs` was 411 lines. The traverse helpers (`along`, `rapid`,
`plunge_axis`, `traverse_s`, `chord_reach`, `detour`, `start_d`) moved to
`cross_travel.rs` without a change (the 400-line law).

**Cost to change later**

- A radial through hole of a twist drill is now deeper by the drill point
  length (about 0.3 d at 118 degrees). A cached cross-drill toolpath that
  was made before this change has the old depth until it is generated
  again. `break_through_from: Tip` gives the old depth.
- When the posts get a radial dwell, remove the two dwell refusals
  (`cross.rs`, `types/dwell.rs`) and their pins together.

**Review fixes: peck progress and radial controls**

The mill peck loop refuses a step when the next depth does not satisfy
`next < t`. This rule matches the radial loop. A finite positive peck can
round to no movement even when the peck count is within the budget. The
refusal keeps that input from causing a loop without end.

The through-depth controls apply when the operation has an axial or radial
through hole. The turning-only axial restriction stays in effect. The help
text describes the radial depth that the kernel now uses.

A new minimum peck or a clamp was considered and dropped. Either would
change an entered peck. The progress check refuses only a step that cannot
move the depth. Leaving radial controls disabled was also dropped because
the radial kernel now reads those values. A later change must keep the
kernel rule, the UI state and their tests in agreement.
