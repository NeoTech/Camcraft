# #2774 - the rotary kinds' heights are radii about the fitted axis

## #2774 - rotary heights read as radii about the fitted rotary axis

**What was decided.** A rotary operation can read a height as a RADIUS about
the fitted rotation axis, not only as a world-Z plane. The stored form is
`RadialHeight { source, offset }` with `RadialSource` = stock OD, model max
radius, or absolute radius. The fields are optional: `clearance_r`,
`retract_r`, `top_r`, `bottom_r` on Rotary Contour and Rotary Parallel, and
`clearance_r` + `top_r` on Rotary Offset. `None` keeps today's Z-plane law
byte-for-byte; the old `*_z` fields stay. One resolver
(`app::operation::radial_heights`) fits the SAME axis the generators pose
about, and the gate (`radial_gate`) refuses at Create, Edit and ChangeKind
when a clearance or retract radius stands inside the work, or when a stated
band crosses (top below bottom). Refusals name the field and the radius.

**Why.** On a turned bar the tool must keep its distance from the axis all
the way round; a Z plane says nothing there. Keeping the fields optional
means an old project file, and every rotary op that never sets a radius,
posts exactly what it posted before. The refusal at the command follows
"Validate early" (Prime Directive): the generator's own law is stated at
the command, so no silent gouge rapid can reach the post.

**Seeds - corrected during the audit.** New contour and parallel ops seed
`retract_r = stock OD + 5.0` and `clearance_r = stock OD + 10.0`; the band
radii stay `None`. Rotary Offset seeds `clearance_r = stock OD + 5.0` with
`top_r: None`. The WIP commit seeded the band radii from stated numbers
too; that changed roughing output on stock out of the box (a regression we
could not pin as wanted), so the seeds drop the band. The panel's unchecked
rows let a user state a band radius on purpose.

**Project version - the current step is v87.** The ladder has stepped
past the v74 rung this entry first recorded: the fields now ride the
v87 rung (`crates/app/src/project/file.rs`'s ladder and
`apply.rs`'s reader), after v79-v85 landed on main between the held
branch and this PR. Main holds v85 for #3194's DXF recipe and the
conditional v86 for #3406's part-in-spindle sub-format, so this rung
stands above both; #4646 takes v88 for chord tolerance, so the two
rungs stack in order. The rung may not share a number with a main
reader's step: main's v86 door maps a v86 file to v85 and its DTOs
ignore unknown keys, so a file written at v86 opened on main with the
stated radii dropped and no message. The assert now requires
`PROJECT_VERSION > PART_IN_SPINDLE_PROJECT_VERSION` - a number no main
reader reads. The migration
is a comment-only no-op all the same: the new fields are `Option` and
serde-defaulted, so a v85 file reads with every radius `None` - exactly
the Z-plane behaviour it wrote - and steps up unchanged, while a v85
reader refuses a v87 file rather than drop the stated radii. One
consequence: an `OpParams`
change moves the operation stamp, so an old project's cached toolpaths
read STALE after the upgrade and regenerate on the next generate. No
data is lost; the user sees a regenerate, not a wrong program. The
current-format example (`examples/first-continuous-4axis-part.camproj`
/ `.nc`) is advanced to the current version in a test-only commit: the
`.camproj` diff is the version number and the stamp, and the committed
`.nc` posts unchanged from the refreshed project. The compatibility
break is declared with a `BREAKING CHANGE:` footer on that commit.

**Viewport law - rings are ADDITIVE.** The radial rings the Heights tab
states draw into the viewport as extra rings about the fitted axis; they
never replace the Z-plane rectangles. The existing `law_tests.rs` viewport
assertions needed zero changes.

**The band law, re-read as a rho-band (user window test).** The maintainer
tested the built GUI on one rotary parallel operation with the Top radius
and Bottom radius rows ticked: the path still cut where the Z heights cut,
not where the two radii bound it. The band radii are therefore a window on
DISTANCE from the rotary axis (rho) - the annulus between two cylinders -
not two planes along the planning axis. This entry supersedes the dropped
option "Replacing the Z planes when a radius is set" for the two band
fields: the band replaces the Z cut window; Z still orders the stations
along the axis. What was chosen:

- Two shared helpers in `motion::multiaxis::radial` (`band_window`,
  `band_select`, `band_trim`), each reading the TOOL TIP's radius (rho)
  about the planning axis; a band that keeps no cut refuses by name
  (`GenError::Empty`, both radii and the reach printed) - never an empty
  path, never the uncut one. Arcs are linearized first at the pattern
  tolerance. A probe of the generators on the test bars shows why there
  are two: on Rotary Parallel each azimuth pass follows the skin across
  the part's WHOLE radial span, so only a per-pass trim can window it;
  Rotary Contour rings each ride one near-constant radius, so whole-ring
  select is the clean law there.
- Rotary Parallel -> `band_trim`: trims each Feed cut run to the band,
  bisecting each edge at the band cylinder (the tip read is convex along
  a straight segment), and drops every link move - the radial relink
  that follows rebuilds all entries, and each band edge becomes a plunge
  point. The old override of the ladder's `top_z`/`bottom_z` by the band
  radii is REMOVED: the ladder plans the whole work; the trim runs after
  `rotary_ends::clip` and before the radial relink. The laid-frame tip
  read is the kind's retip law: the ball centre stands one tool radius
  up the frame's own z, and the read is that centre's radius minus one
  ball - the ball's closest reach to the axis.
- Rotary Contour -> `band_select`: keeps or drops whole runs (rings) by
  their rho range against the band, and writes a separator Rapid between
  kept runs so the relink reads them apart; a stated band also forces
  the radial relink. The contour tip read is the stored radius minus one
  ball. The axial stations stay the Z ladder's. The select never chops a
  ring at an edge: the finest kept ring can stand a step inside the band.
- Rotary Offset: `bottom_r` floors the develop ladder's descent, so the
  unrolled ladder stops at the Bottom radius cylinder; `band_window`
  still answers a wrong ordering by name.
- The gate: the band ordering refusal is now `top <= bottom` ("stands
  below or at Bottom radius"), and a new refusal catches a top radius at
  or above the Clearance radius ("the rapids would run through the
  band"). Both name the fields and the numbers.

Dropped: keeping the height reading of the band fields (the user's test
shows it cuts outside the cylinders the radii state); and clipping after
the relink (the relink's rapids would already have crossed the band);
and using select for Rotary Parallel (a probe shows every parallel pass
touches every radius the skin reaches, so select is a no-op there).
Known cost of the parallel trim, stated to the maintainer: a pass that
crosses a band cylinder many times along the axis - a twisted or
hexagonal part whose skin moves in and out across the band - yields one
kept stretch per crossing, and the relink makes each crossing a retract,
index and plunge. That "comb" of radial moves is what an annulus window
means for a parallel pass; the maintainer tests the trimmed build in a
window before it ships.
Pinned by `the_parallel_band_cuts_between_two_cylinders`,
`a_parallel_band_that_crosses_no_skin_is_refused_by_name`,
`the_contour_band_windows_its_rings_by_radius` and
`a_contour_band_that_crosses_no_skin_is_refused_by_name` in
`crates/motion/tests/rotary.rs`, and by the rewritten document-level pin
plus `a_band_at_the_clearance_cylinder_is_refused_by_name` and
`a_band_that_crosses_no_skin_is_refused_by_name` in
`crates/app/tests/rotary_verify.rs`.

**Panel row scoping (review fix on this branch).** The four radial slots
share one row helper, and its fields share one id salt. Two enabled slots
collapsed into one egui id: the tree showed ONE From combo carrying the
last drawn row's selection. `radial_row` now scopes its fields with
`ui.push_id(title)` - the same law `height_editor` follows with its tag.
The new structural test `crates/ui/src/egui_app/radial_rows_tests.rs`
pins it: one combo per enabled slot, one echo per enabled slot, and the
checked/unchecked state per slot.

**MCP surface.** No new command was added: the radial fields are new
optional members of the existing operation parameters, and the MCP
create/edit tools round-trip them through the same params JSON (serde
defaults keep old scripts working). If a script verb turns out to need a
dedicated radial entry, that is a `P5` `source:agent` follow-up, not a
blocker for this PR.

**Considered and dropped.**
- Required radial fields (breaking): dropped - it would force a migration
  and re-gate every rotary program for no safety gain.
- Replacing the Z planes when a radius is set: dropped at the time - the
  gate's band law and the generators need both readings (Z still orders
  stations along the axis), and the additive viewport law keeps the two
  pictures honest. (Superseded for the two band fields by the rho-band
  entry above.)
- A second axis fit in the UI echo: dropped - the echo reads the app
  resolver through the `height_memo` cache, so the panel, the rings, the
  gate and the generator answer for one and the same line (frame-cost law,
  #2238; counter test in `crates/ui/src/height_memo_tests.rs`).

**File-size note.** `crates/ui/src/operations.rs` stands at 654 lines; it
was 597 on main. The 400-line law asks for a split along the domain seam;
the echo helpers (the twin pair `height_echo` / `radial_echo` and
`resolve_all`) are the natural seam. The split is deferred to keep this
PR's diff to the feature; it owes a small refactor follow-up.

**Test-environment note.** The `camcraft-ui` lib suite in parallel threads
crashes one run in two on this machine (STATUS_ACCESS_VIOLATION). It does
the same on origin/main, so it is pre-existing and not this branch. The
full lib suite was verified with `--test-threads=1`: 1280 passed, 0 failed,
7 ignored (main serial: 1277 + 1 earlier radial cache test + 2 new radial
row tests).

**Cost to change later.** The stored form is the expression, so moving the
default source set or the seed offsets is a one-line change in
`kinds::seed`. Making the band radii required, or changing what
"stands inside" floors on, touches the gate and its pinning tests in
`crates/app/tests/rotary_verify.rs` only.

**Review rework (PR #4379, nine findings).** The laws the rework fixed,
each pinned by its own test:

- **Tip-to-center conversion.** The contour's radial relink
  (`radial.rs::radial_relink_z`) treats the stated radii as TIP radii and
  places each link's ball center one ball radius outside it - the same
  conversion `rotary_links::radial_relink` already applied to the parallel
  twin - so the posed tip stands at the stated radius, never one ball
  under it.
- **One-sided bands.** `band_window` honors a Bottom radius alone (the
  band runs from the floor cylinder out to the skin's end) and a Top
  radius alone (from the axis out to the ceiling cylinder); no stored
  radius goes unread.
- **Closed band edges.** `each_band_span` keeps a span that starts, ends
  or sits ON a band cylinder with one closed-interval rule for constant
  and tangent spans alike.
- **The judged axis.** The resolver (`radial_context`) reads the radii
  about the SAME axis generation turns about - a stated axis judged
  against the model's faces, the free fit only when nothing is stated -
  and the display cache keys the axis statement, the machine's
  work-turning rotary lines and the work offset origin.
- **Radial input validation.** `OpParams::is_sane` checks every set radial
  field (finite offsets, an absolute radius never under the axis), and
  `radial_gate` surfaces resolution failures and range/ordering refusals
  it used to discard. The same door runs on create, edit, paste and
  retype.
- **Ring basis.** The viewport ring's second perpendicular is `dir × u`
  (an orthonormal basis), never re-perpendicularized through `off_axis`.
- **Zero display.** The panel echo displays the resolved zero for the
  field that permits it (the Bottom floor, the checkbox default).

**Review rework (PR #4379, three reproduced defects at head `ca1fe00d`).**
One law closes the class instead of three patches:

- **What was decided.** A single whole-output guard
  (`motion::multiaxis::radial_guard::guard_band`) runs inside
  `band_select` and `band_trim`, at the generator door a stale project
  file cannot bypass. It reads every kept cut tip at its REAL radius and
  refuses with the move index and radius when one stands outside the
  closed band. A laid contour now applies the band to its rings before
  the laid relink and maps the stated clearance/retract into the laid
  frame; a band off the skin refuses there. One `real_radius` read
  (`|rho|`, never a clamp at 0) drives the coverage test, the diagnostic
  reach and the guard; the per-span edge solve keeps the signed value
  because it encodes the side of the axis.
- **Why.** The review reproduced a laid path that ignored all four radial
  fields, a crossed tip clamped to radius 0, and a station spanning
  R3..R12 kept whole inside an R4..R6 band. A guard on the whole kept
  ladder catches each, and the next case of the same class, without
  weakening the envelope law or the one-sided and closed-edge rules
  already pinned.
- **Considered and dropped.** Trimming an over-wide station span-wise was
  dropped: a contour ring is kept whole by design, and a refusal names
  the bad move rather than inventing a cut the ring cannot make. Clamping
  the crossed read at 0 was dropped - it is the defect itself.
- **Cost to change later.** The guard reads banded cut ladders only, so
  another rotary kind with a band must call the same two selectors, or
  add its own call at its selection door.

**Review rework (PR #4379, three defects at head `b2ae8473`).**

- **What was decided.** The chord check now reads the exact extrema of a
  chord's SIGNED radius: a ternary search on the convex signed read finds
  the one interior point where `|rho|` can peak, and a sign change reads a
  dip to zero. Both `chord_covered` and `guard_band` sample those points, so
  the guard sees the whole kept Feed, not only its two record ends. A
  radial band now refuses without a radial Clearance radius in both
  generators; an axial station is never a tip radius. The two banded kinds
  seed the retract hop BELOW clearance, and the command gate names a
  retract raised above clearance instead of letting the relink clamp it
  away.
- **Why.** `|rho|` has two valleys on one chord. The old search sat in a
  radius-0 valley and passed a chord whose mid-point stood 5 mm out of an
  R0..R2 band; the guard read only the ends. A band alone used the 33 mm
  axial clearance station as a radius. The seeded +10 retract was clamped
  to the +5 clearance with no message.
- **Considered and dropped.** A ternary search on `|rho|` was dropped:
  it is not convex and cannot find the peak. Silently clamping the hop
  was dropped: a stated field must act or refuse by name. Converting the
  axial station to a radius was dropped: the two frames must not mix.
- **Merge of main (commit `82ea3b3d5`).** Both sides of the v85 rung are
  kept: main's DXF recipe step and this PR's radial-heights step share
  v85, and main's conditional v86 part-in-spindle step stays above it.
  No new project version is taken. Class DELTA: the two ladder comments
  were joined by hand at the conflict.

**Review rework (PR #4379, head `b87fd117`: B1, the version step and the
record).**

- **What was decided.** A chord reaches radius zero when the signed
  minimum is at or below zero and the larger end stands at or above zero.
  That one rule drives both `chord_covered` and `guard_band`; a convex
  signed radius that is positive at both ends can cross zero twice and
  hide the dip under an end-sign test. The radial fields now ride ladder
  rung v86, above main's v85, so a v85 reader refuses the file instead
  of dropping the fields on resave. The seed record states retract at
  stock OD + 5 and clearance at stock OD + 10, as the code does.
- **Why.** A kept tip at real radius 0 passed an R1..R2 band; a v85
  reader silently lost the new fields; the record named the opposite
  seed order. Each is a silent wrong answer or a lost field.
- **Considered and dropped.** Taking rung v87 was dropped: #4646 holds
  it for chord tolerance, so rungs 86 and 87 stack in order. Moving
  `PART_IN_SPINDLE_PROJECT_VERSION` was dropped: it is a conditional
  sub-format at v86, not a ladder rung, and the assert now allows the
  two numbers to coincide.
- **Merge of main (commit `f5213026`).** Three hand-resolved hunks: the
  Rotary Offset ladder joins main's allowance shift with the stated
  radii, the laid-bar hint keeps main's longer text with the radial
  rows, and `pane_fold` keeps main's #4793 explanation of the 93-warning
  literal. Class DELTA.
- **Main-inherited pins.** The refreshed main carries two stale test pins
  from #4975 and #4866 (issues #5004 and #4984). The same test-only
  re-pins from PRs #5008 and #4988 are taken here, with no generator
  change, so the touched app suites stay green on this head.

**Review rework (PR #4379, heads `dd91f8cb`/r3: V1, V2, F2 second round).**

- **V1 - the rung stands at v87, on a number no main reader reads.**
  What was decided: `PROJECT_VERSION` steps 85 -> 87. Main's reader
  already maps a v86 file to v85 (`apply.rs`'s #3406 door) and its
  `ParamsDto`s ignore unknown keys, so a v86 file opened on main with
  the stated radii dropped and no message - the rung's whole claim was
  false at v86. The assert now reads `PROJECT_VERSION >
  PART_IN_SPINDLE_PROJECT_VERSION`. A pin in
  `machine/part_in_spindle/review_pins.rs` states a file with the radial
  fields does not say 86 (the ladder writes 87, a version past the
  spindle step stays refused). #4646 moves to v88. Considered and
  dropped: keeping v86 with no barrier (the loss the review reproduced);
  refusing unknown fields with `deny_unknown_fields` (a format-wide
  break that outruns this PR).
- **V2 - the merged band x allowance rule of Rotary Offset is candidate
  (b), and it is pinned.** What was decided: inside the band, the stated
  Bottom radius joins the ladder as `max(band floor, rho_min + leave)`
  and the stated Top radius as `min(stated top, shifted top)` - the band
  can only narrow the allowance-shifted ladder, and its floor never
  goes under the part skin plus the leave. A plane under `rho_min +
  leave` reads its islands under the mesh as air and can cut the seam
  curtain toward the axis. Pinned by
  `a_stated_band_narrows_the_ladder_but_never_dips_under_the_skin_plus_leave`
  in `crates/motion/tests/multiaxis/rotary_offset_allowance.rs`: the
  axis-touching cylinder (the caps' vertices sit on the axis, so the
  wrap is open at the bottom and no down-facing face hangs there), a
  leave of 0.3, and a stated Bottom of R0 - the field's valid default -
  under the skin-plus-leave of 10.3. The pin reads EVERY cut, the seam
  curtains included, and requires the deepest tip at 10.3: the merged
  rule floors the ladder back up, so no plane under the mesh is ever
  generated. Under candidate (a) (`lo`, the band floor wins) and under
  the leave-lost variant (`lo.max(rho_min)`), the ladder's last plane
  stands one leave under the mesh, reads as air, and cuts the whole
  cover to the axis: both mutations go red with the deepest tip at
  0.000. The earlier form of this pin (a band floor of 9.0, interior
  stations only) could not tell the rules apart: the cylinder's
  `rho_min` is 0, so every candidate floored at 9.0, and the station
  filter hid the curtain columns; the r8 review called that out, and
  this fixture replaces it. A closed tube cannot pin the rule: its bore
  face is a down-facing face whose hanging shadow already covers every
  column, so planes under the mesh cut nothing there (the r8 review's
  own probe saw the same path under both rules). The 07:27Z question to
  the maintainer stays open; this entry states the pinned rule the PR
  ships.
- **F2 second round - a radial Retract without a radial Clearance is
  refused.** What was decided: the refusal, by name, in three doors -
  `radial_gate` (the command path), and the two generators
  (`rotary_contour_about`'s standing frame, `rotary_parallel_about`),
  mirroring the band-without-clearance refusals, because a path made
  straight through the API skips the command gate. Why: with a retract
  alone, `clear = clearance_z.unwrap_or(the axial station)` read a Z
  station as a radius and `hop = min(retract, clear)` clamped the
  stated 50 to the 33 mm station - the stated retract silently lost.
  Pinned by `a_standing_retract_without_a_radial_clearance_is_refused_by_name`
  and `a_laid_retract_without_a_radial_clearance_is_refused_by_name` in
  `crates/motion/tests/multiaxis/rotary.rs`, and by
  `a_retract_without_a_clearance_radius_is_refused_by_name` in
  `crates/app/tests/rotary_verify.rs`. Considered and dropped:
  defining the derived behavior (the hop at the Z-derived cylinder) -
  it mixes the two frames and loses a stated field without a word.
- **Merge of main (commit `78aa2536`).** Clean auto-merge, no hand
  edits. Class SAME.
