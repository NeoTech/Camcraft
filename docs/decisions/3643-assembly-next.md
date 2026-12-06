## #3643 - A boring bar in a VDI sleeve on the lathe

**Plan (the next step after PR #5188).** The open items of #3643 were: a
command that clears a component's mesh body, the boring-bar overhang in a
sleeve, and #1041. This step takes the sleeve: a turning stack whose root
is a VDI sleeve with a round bore, a boring bar in the bore, and an insert
in the bar's seat. Before this step the app refused each VDI root by name,
and the resolver could not derive an orientation for it.

**Decided.**
- One reader of the stack's shank, `camcraft_tools::lathe_assembly::shank_of`,
  gives the station and the side (OD holder or boring bar). The resolver's
  orientation derivation and the app's station both use it, so the two
  cannot disagree.
- A rectangular shank root is an OD holder across the spindle; a round or
  Weldon shank root is a boring bar along it (both as before).
- New: a VDI root whose CSW coupling is a round or Weldon bore is a
  boring-bar sleeve. The stack is on the axial station, and the
  orientation derives as for a bar root (3, 4 or 8 by the seat's hand and
  the insert).
- The bar sits on the sleeve's stated bore stop (review of head
  `a274e98e2`, BLOCKER 1). Before, the spindle chain put the bar's MCS on
  the sleeve's nose face and ignored a stated stop: the whole bar hung out
  of the bore and the bands put the sleeve too far from the tip (a bar
  50 mm in read 50 mm too far). Now the resolver moves the bore's frame
  the stop depth up the bore before it places the stack
  (`lathe_assembly_sleeve.rs`). A bar (any child of the sleeve that is
  not a solid tool) with no stated stop is refused by name
  (`SleeveSeat`), and so is a stop so deep that the cutting point sits
  in the sleeve. A solid tool in the bore stays with the spindle chain,
  which already seats it on the stop.
- A bar turned in its bore takes the cutting point off centre height
  (BLOCKER 2: 5 degrees with the insert 17 mm off the bar axis is
  1.48 mm). Every lathe assembly is now refused by name (`OffCentre`)
  when its tip is more than `CENTRE_TOL` = 0.01 mm off the turning plane
  (the plane of the spindle axis and the station's radial direction,
  through the root's origin). Why 0.01 mm: an offset `e` turns a radius
  `R` about `e^2 / 2R` too large and leaves a pip of about `e` at the
  centre; at 0.01 mm that is under 0.00005 mm on any radius of 1 mm or
  more, and the pip is within a facing finish. A larger limit lets a
  wrong seat frame through; float dust is far below it.
- The insert's parent (the bar) runs along the sleeve's axis also when an
  adapter stands between them (SHOULD-FIX): its placed frame is judged
  against the root's +Z, and a bar across it is refused by name
  (`OffAxisBar`). Before, only the root's own ports were judged.
- The bar sits on the stop of the bore that it is actually in, at every
  level of the chain (review of head `fbc46d96e`, BLOCKER 1). Before, only
  the bores of a sleeve root were moved to their stop: in sleeve, adapter,
  bar, the bar stayed on the adapter's nose face (a stop of 30 mm on the
  adapter put the tip at -250.2 mm, not -220.2 mm), and the sleeve and the
  adapter were judged 30 mm too far from the tip. Now each child that is
  not a solid tool, in a component with a round or Weldon bore (a VDI
  sleeve, a reduction adapter, a round-shank adapter as the root), sits on
  that bore's stated stop, or is refused by name (`SleeveSeat`, which now
  names the component with the bore). The cutting point must stand out of
  each bore it descends from, with each nose face read in the root's
  frame (a stop so deep that the cutting point is in the adapter, or in
  the sleeve above it, is refused). This also closes the review's NIT: a
  round-shank adapter as the root seats its bar on its stop. Dropped:
  seating only on the stop of the sleeve and refusing an adapter between
  sleeve and bar. An adapter in the sleeve is common, and the same law
  covers it.
- The side of the cut is judged without bodies (BLOCKER 2). A bar turned
  half a turn in its bore is on centre height, so `OffCentre` passes, and
  with no bodies `BodyPastEdge` cannot see it; the nose centre was put on
  the wrong side of the cutting point (tip -17.8 mm, not -16.2 mm) and
  orientation 3 did not describe the tool. Now, when the insert's parent
  runs along the spindle (a boring bar), its cutting point must stand off
  the bar's axis on the X side that the orientation states (the sign of
  the orientation's X offset): else it is refused by name (`CutSide`).
  The rule reads only the geometry, so a bar turned half a turn with the
  mirrored orientation (2) resolves, with its nose centre on the correct
  side. Orientations 5 and 7 state no X side and are not judged; an OD
  holder (its shank across the spindle) is not judged here, and its
  bodies and seat are judged as before. With bodies, `BodyPastEdge` is
  still named first. Dropped: deriving the orientation from the turned
  bar. A derived orientation would hide a bar that was turned by mistake.
- The bar's axis (`OffAxisBar`, which now names the root) is also judged
  when the bar sits in a bore of a root that is not a sleeve.
- The centre-height limit has a tight pin (review SHOULD-FIX): a turn of
  0.05 degrees (0.0148 mm off) is refused, 0.03 degrees (0.0089 mm) is
  not.
- **The one invariant (review of head `3a5e73f88`).** Three rounds each
  closed only the probed case. The side check read the origin of the
  insert's parent, so a head or a port off the bar axis moved the
  reference: a turned bar was accepted and the valid one refused. Now
  one invariant states what the chain must do, and every geometric check
  of the cut is read from the same composed transform: *in the root
  (turret) frame, the composed transform of the whole chain puts the
  cutting point on the X side and at the centre height that the
  orientation states.* Read on the composed cutting point only:
  - centre height: its distance from the turning plane through the
    root's origin (`OffCentre`, at most `CENTRE_TOL`);
  - side: its X distance (the station's radial direction) from every
    turning axis of the chain that runs along the spindle has the sign
    of the orientation's X offset (`CutSide`). The turning axes are the
    axis of each bore that the cutting item descends from (the line
    about which the bar or the adapter in it can turn, composed into the
    root's frame), innermost first, and the root's own axis. No origin
    of a single link (the head, the insert's parent) is read;
  - for a root that is a sleeve or has a round or Weldon shank (a
    boring-bar station), the insert's parent runs along the root's axis
    (`OffAxisBar`). This now also covers a face coupling (KM) across the
    axis of a round-shank root (review SHOULD-FIX), not only a bar in a
    bore.
  A table-driven test sweeps chains (bar direct, bar in sleeve, bar in
  adapter in sleeve, adapter turned in sleeve, round-shank adapter root,
  a head off the bar axis) x bar turns (0, 90, 180, 270, -180 degrees)
  x orientations (derived, 1-8, the mirrored 2 and 6 included) x with
  and without bodies, 495 cases, against an expectation written by hand
  from the geometry in the test (its own copy of the orientation chart).
  The mutations "side read from the insert parent's origin", "sign
  flipped" and "root axis dropped" each turn it red. Dropped: judging the
  side from the root's axis only (an eccentric bore would then pass a
  turned bar) and from the direction of the insert's frame (a stated
  mirrored orientation on a turned bar is a valid tool and resolves
  today). Not in this PR (review NIT, older than this PR): with no body,
  a stated orientation whose Z sign contradicts the seat's hand is not
  compared with the seat; it stays open on #3643.
- `shank_of` and the sleeve law moved to `lathe_assembly_sleeve.rs`
  (NIT: `lathe_assembly.rs` was near the 400-line limit).
- The station is stated only when each port that a child sits on runs
  along the sleeve's own +Z. A bore across the sleeve, or one that points
  back, is refused by name (`OffAxisBore`: the sleeve and the port).
- A VDI block (a rectangular pocket) stays refused by name: radial or
  axial is not stated by the coupling.
- The collision body is unchanged in kind: the bands are read on the
  bodies of the whole stack (sleeve and bar together), the insert plate is
  left out, and each existing refusal (`BodyPastEdge`, `TipAway` and the
  other clearance refusals) applies. A bar turned so its body stands past
  the cutting line is refused by name.
- The bands are read on every body of the stack or on none (pre-review
  of PR #5426). When one non-insert component states a lathe body, each
  other non-insert component must state one too; a component with no body
  is refused by name (`NoBody`). Before, it was skipped in silence: a
  sleeve with no body under a bar with a body gave bands from the bar
  alone, so the sleeve (the widest obstacle) was not judged. Rule: every
  component that the clearance depends on is each component except the
  insert, because each one stands in the turning frame next to the part.
  Two stacks keep their behaviour: a stack where no component states a
  body has no bands (as before: the tool has no lathe body and is drawn
  and judged as a bare turning tool), and a holder with only its root body
  and the insert is unchanged (the insert plate is judged by its cut
  model, never by the bands).
- A sleeve port with no frame is not judged by `shank_of`; the spindle
  chain refuses that mount by name (`MissingFrame`). A test pins it.

**Why.**
- A boring bar in a VDI sleeve is the common way to hold a bar on a
  turret lathe. The tools-crate test already resolved it with a stated
  orientation; only the station and the orientation were missing in the
  app, which cannot state an orientation for an assembled tool.
- The check on the bore direction keeps the station a fact of the
  geometry, never a guess: a station that does not match the bore would
  place the tip and the bands wrong.

**Dropped.**
- A command that clears a component's mesh body (the follow-up named in
  `3643-component-mesh-picker.md`). The row keeps no copy of the body
  that the mesh replaced, so a clear can only drop the record (and leave
  the mesh body with no source) or restore a library copy, which
  `SyncDocumentComponent` already does. A clear needs a decision about
  the restored body first; it stays open on #3643.
- A set overhang of the bar out of the sleeve (`Mount::projection_mm` on
  the bar). The spindle chain gives a stickout only to a solid tool,
  measured to its cutting tip; a bar's overhang needs its own reference
  (the CRP of the seat) and its own refusals. It stays open on #3643.
  Until it lands, a bar that states an overhang is refused by name
  (`SleeveSeat`: state the bore stop instead), never ignored.
- A VDI station from the turret (radial or axial VDI blocks): the
  document does not state the turret yet.
