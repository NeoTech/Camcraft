## #4308 - 2D Contour: finish bands on whole-model sources (slice 2)

The second slice of #4308. Taken unattended. The PR uses `Refs #4308`:
the issue stays open for the forms that remain (below).

**Decided.**

- The whole-model sources (`Entity`, `Stock`) take the finish sequence of
  #4303. Each radial band plans the whole-model contour again at its own
  radial allowance: its rings, depth bands, re-slices, area controls,
  start and exit picks and leads. All rings and depth bands of one radial
  band are cut before the next band starts.
- The floor stays at the operation's stock to leave S. The whole-model
  planner (`contour_whole::plan_whole`) now takes the floor allowance
  apart from the radial one. The slices (`whole_region_at`,
  `next_region`), the depth ladders (`ladder`, `reach_up`) and the
  outline-split probe read the floor allowance; the ring offsets read the
  band's allowance. The plain path passes S for both, so it is unchanged.
- All radial bands are planned before any band is emitted. Each lead room
  is then fenced against the rings of every other band on a shared level
  (the #2677 fence, across the radial bands, as #4303 does for picked
  rings). Without it a finishing lead crossed the rough band's wall cut
  and the verifier blocked the post ("feed moves cross in XY at shared
  depth"). The fence can shorten a lead; the wall cuts stay those of the
  plain contour at that allowance.
- A source without a part solid (the stock, a non-solid model) cuts its
  one section region with `contour_finish_bands` with no part, the same
  call as picked rings without a part.
- The new motion entry point is `machining2d::contour_finish_whole`. It
  uses the schedule, field refusals, work bound, band join (rise to
  clearance) and band-named refusals of #4303. A band that cannot be
  planned or emitted, or that cuts nothing, refuses the operation.
- Inside on a whole-model finish is refused by name in motion. The
  generator already refuses Inside on every whole-model source.
- The refusal text of the finish gate now names the three forms that it
  cuts: "the finish sequence cuts picked closed rings, picked open runs
  or a whole-model source, not ...". The 3+2 tilt refusal in `job.rs`
  uses the same words.
- The carry of material top (`carry_need!`) reads the reach of the
  walked regions of the rough band; the whole banded path is generated a
  second time when the carry applies, as the plain path does.

**Still refused by name (later slices of #4308).**

- Closed rings and open runs in one pick list.
- An explicit open boundary, and a DXF sketch source.
- Tabs, 'Do not touch' items, Control and Wear compensation, and a 3+2
  tilt, as in #4303.

**Dropped.**

- Wrapping the existing whole-model generator in `contour_finish_each`
  (one plain run for each band). It moved the floor with the allowance
  and gave no fence between the bands; the verifier blocked the result.
- Bands inside each depth band (depth band 1 at all radial bands, then
  depth band 2). The issue asks for all rings and levels at one offset
  before the next offset.
