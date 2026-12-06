## #5502 - Operation page plan B, the Contour pilot

**What was decided.** The 2D Contour page is one column: a header row
(kind icon, "Operation: {name}", a more-menu with Rename, Clear toolpath and
Delete operation), a fixed status band with one state word and one sub line,
six fold groups with a one-line summary while folded (Tool and cutting
data, Geometry, Heights, Passes, Lead in / Lead out, Accuracy and output),
compact height rows with a result line, and a fixed action band of
Generate, Apply and Close. Every other kind keeps the tab bar, the legacy
status line and the six-button action bar until its page family follows.
The open questions of the plan were taken with the recommended answer:

- **Q1, header row in the card body.** The kit owns the card header (static
  title, panel menu). A dynamic card title needs a change to the workspace
  engine and the kit's presentation API, so the pilot draws the header row
  in the body. Follow-up: put the name and the menu in the card header.
- **Q2, Geometry open first** (the mockup opens Heights). Viewport picking
  is locked while Geometry is folded, and picking is the first step on a new
  operation.
- **Q3, the status band is fixed above the scroll.** A failed or stale state
  stays in view at 1024 x 640 after any scroll. The sub line has its own
  small scroll capped at about 40 percent of the page height, so a long
  failure reason is never cut and never pushes Generate off the card.
- **Q4, Stepdown stays in Heights** (not in the accepted decisions).
- **Q5, the result line shows program Z** (world Z minus the WCS origin Z)
  with the work offset word ("= Z 10.000 mm in G54"). The Heights key card
  still shows world Z; the "in G54" suffix separates the two readings and
  is never dropped from a claim. Follow-up: give the key the same reading.
- **Q6, the Heights key is not tied to the Heights group** for now; decide
  it with Q2 in the next page family.
- **Q7, the band says "Never generated"** while the Properties pill says
  "Not generated". `OperationState::headline()` is the one place to take
  the words from when the pills are aligned.

**The work offset claim.** The result line and the folded Heights summary
claim a work offset only when the setup's WCS rotation is the identity, the
WCS is not flipped in Z, the setup is not part-in-spindle, and its work is
judged as a mill's. Anywhere else the line reads `world Z {z} (no work
offset claim: ...)` in dim ink, with no "=" and no " in ". The plan named
`part_in_spindle::stations_in_use(..).is_none()` for the part-in-spindle
condition; that function is crate-private in `camcraft-app`. The public
`part_in_spindle::active(world, setup)` answers the same question (the
private one returns `None` exactly when the effective setup is not active),
so the UI uses it and the app crate is not touched. With no WCS placed the
post writes origin 0, and so does the line.

**Other choices.**
- The titled wrappers "Cutting passes" and "Feed rates" around the Feeds
  rows are dropped on the Contour page: the group title replaces them.
- The `pocket_fit::advice` note stays under the Geometry picks; it costs one
  call and is `None` for a Contour today.
- The more-menu button shows three middle dots and carries the accessible
  name "Operation actions" (set on its AccessKit node).
- The group header and the more-menu are chrome: custom paint and raw
  buttons. Rows and fields go through the form helpers (`prop_row_wide`,
  `row_result`).
- `op_tab` keeps its meaning, "the section revealed last": a new value
  opens its group on the next frame. Code that sets it keeps working.
- `contour_auto_side` (the Auto side note) runs only for the Geometry pass
  of `params_fields`, because every reader of the note sits under Geometry
  and the page runs `params_fields` once for each open group.
- `tests/op_page_names.rs`' section loop skips plan-B kinds; the new
  `every_input_of_the_six_groups_has_one_name` covers the Contour.

**Considered and dropped.** A stacked page with the band inside the scroll
(the issue's "one column" read literally): a failure would scroll out of
view. A world-Z result labelled "in G54": wrong whenever the WCS is not at
world Z 0.

**Cost to change later.** The page is behind `op_groups::plan_b(kind)`;
other kinds join by adding their kind there and re-guarding their rows.
Moving the header into the card header needs a kit API change.
