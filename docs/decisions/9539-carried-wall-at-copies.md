## #9539 - Lateral rapids at a copy read the conical cutter tip

**What was decided.** In `camcraft_sim::verify::rapid_stack`,
`rapid_hits(..., Reads::Whole)` evaluates the cutter band against
`Cutter::judged(cx.tool, cx.cutter).lift_at(...)` at the minimum plan distance
from each cell to the rapid trace. `rapid_copies::judge` keeps `main`'s
`first = carried_first` replacement for carried stock: `feed_copies::judge`
also reads `first`, and reverting `first` to `raw.solid` allowed a Bore
holder to strike a standing boss at a later copy without warning.

**Why.** In #9539, Setup1 carried a stepped stock with a 28.0 mm land and a
taller wall into Setup2. On `main` before #9539, the cutter band at copies
was checked as a flat disc (`lift_at = 0.0`), which falsely held clear
conical-drill hops over Z30 walls. Evaluating `Cutter::lift_at` at copies
aligns `Reads::Whole` with `verify::rapids` and `#9455`: #9539's `118`
degree `DR-0600` drill cone clears `Z30` geometrically and posts, while taller
walls (`Z33.5`, or `Z31.1` in `rapid_stack_tests`) or flat-ended tools (`180`
degrees) are held. Sub-cell thin walls and ribs are already handled by
`DeclaredGaps::touched` (#9369) and single-setup cuts clearing Copy 1 only by
`PriorPlan::at_each_copy` (#9212).

**Stamp (#9860).** `stamp_9001` writes `conical-cutter-at-a-copy-9539` for
operations that are at pattern copies (or beside blocks of other folders),
read carried stock, and use a tool with `Cutter::lift_at(r) > 0` (including
conical drills, ball end mills, and bull-nose tools), so a clear job saved
before #9539 reads Stale once and posts after regenerate. Because the
condition keys on carried stock rather than on whether a carried wall exists,
a carried job with no wall (including one saved by current `main`) also reads
Stale once. An old saved path of a job with no carried stock stays held until
Generate (the safe side).

**What was dropped.**

- Reverting `first` back to `raw.solid` in `rapid_copies::judge`: dropped
  after review caught a Bore holder striking a standing boss at copy 3 when
  Setup1 had cut elsewhere (pinned by `lateral_wall_copies_9539`).
- Replacing `first` everywhere with `-inf` (checking full `solid` without
  `first`). That would trigger grid quantization and `model_excess` halos
  along edges where Copy 1 already stood cleanly beside `first`.
- Checking the cutter as a flat disc at copies (`lift_at = 0.0`). That
  falsely refused clear conical-drill hops over Z30 walls and conflicted with
  `#9455`.
- A separate `thin_gaps_onto` helper and `first_cut` subtraction in
  `rapid_copies`: `upstream/main` already solves sub-cell walls with
  `DeclaredGaps::touched` (#9369) and single-setup Copy 1 cuts with
  `PriorPlan::at_each_copy`.

**What it costs.** `rapid_stack::meets` evaluates `min_dist_cell_to_seg` and
`Cutter::lift_at` per reached cell when `Reads::Whole` checks the cutter band.

**To change it later.** Drop the `conical` `Cutter::lift_at` check in
`crates/sim/src/verify/rapid_stack.rs::meets` and the
`conical-cutter-at-a-copy-9539` salt in
`crates/app/src/operation/stamp_9001.rs`.
