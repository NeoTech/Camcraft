## #8469 - 2D Contour, Inside: a Ramp transition after another entry ramps on the cut path

**What was decided.** The defect is fixed by the rule that #8810 brought to
`main`, and this PR pins it. On the bore side (`contour_bore::bore_entry`) a
level after the first engagement takes no straight ramp chord when the
operation's entry is not a Ramp (Helix, Plunge or Arc) and the level
transition is a Ramp. It zig-zags along the lead-in and the ring, which the
levels above cut. This PR changes no motion code and no stamp. It adds:

- the pins of #8469: at most one stepdown for each cut, each lower descent on
  the cut path, and no rapid in carried stock over the retract plane;
- a pin that no feed goes through the wall between two pockets or through an
  island, for each entry and level link;
- two pins in the application, for a sketch chain set to Inside on an Outside
  operation, and for a stock top over clearance by a rounding difference.

**Why.** An entry of another arm cuts only the path of the first level. The
bore side never cuts the core, so the core stands at the top of the cut at
each lower level. A straight chord across it cut 6.26 mm (Helix) and 5.13 mm
(Plunge) at a 4 mm stepdown on the issue's square pocket.

**Considered and dropped.**
- This PR's first rule (`prev_z < clearance_z` in place of "not the first
  engagement"), together with the check of `main`. A later ring's first level
  then skips the wall check and keeps the straight chord, which can feed
  through the wall between two pockets.
- This PR's own rises over carried stock (`hop`, `rise`) and its salt
  `stamp_8469`. `ContourParams::carried_hop` lifts the same crossings for each
  entry, and `stamp_8810` marks each 2D Contour stale one time.
- A return to the straight chord where carried stock stands over clearance.
  No rise can clear that stock, so each lower crossing meets it. The chord cut
  the uncut core at full depth, and `main` has no such exception.

**Cost to change later.** One condition in `bore_entry` (`on_path_only`). A
stock model that knows what each level opened could permit a chord over opened
stock again. That changes paths, so it needs its own salt.
