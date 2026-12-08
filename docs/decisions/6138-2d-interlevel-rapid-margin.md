## #6138 - 2D Contour and 2D Pocket: lower-level ramp and helix entries rapid only to the plunge height over the floor above

**What was decided.** A lower level of a 2D Contour (ramp entry, outside
side) and of a 2D Pocket (ramp, zig-zag ramp, helix and arc entries, and
the ramp or helix level transitions) that lifted to a link plane `tz`
(clearance or the retract plane) plans its descent from the floor of the
level above plus the plunge height, capped at `tz`. The rapid down stops
there; the arm (ramp, zig-zag, helix) runs the rest as a feed. This is the
2D form of the #3671 rule for 3D Pocket (`(top + plunge_height).min(link
plane)`).

- 2D Pocket: `ladder_links::lifted_from(prev_z, tz, m)` gives the start
  plane to `descent::plan` (`push_lifted`) for the Clearance and Retract
  level links, and for a keep-down link whose stay-down feed was not proved
  and lifts to the retract plane (the plan is made again from the lifted
  plane). A proved keep-down link (the tool stays on the floor) and the
  first level are unchanged. `descent::descent_from` is unchanged, so pass
  restarts (whose `from` already holds the plunge height) do not get it
  twice, and a ramp to depth keeps its start over the top.
- Crossing stand-in: the band between the floor above and the plunge height
  over it is cut air, but an arm that runs through it can cross an earlier
  entry of a different shape in that band (seen: a non-centre-cutting tool,
  helix stand-ins on level 1 and a ramp transition on level 2), which the
  verifier's Crossing law flags. Where the lifted plan crosses and the plan
  from the floor does not, the arm starts on the floor above as before and
  the band over its start is fed straight down at the plunge feed, named
  (`entry: a descent from the plunge height over the level above crosses an
  earlier entry - fed straight down to the level above first`). The rapid
  still stops at the plunge height.
- 2D Contour: `wall_ramp` caps a lower level's start at `tz` (the tool
  stands there after the level lift) and adds the plunge height to the
  floor above. With ramp to depth a lower level ramps from the top of the
  cut plus the plunge height, capped at `tz`, as the pocket does; before,
  the cap at the floor above made it the same rapid to the floor. The
  same crossing stand-in applies: where the lifted ramp crosses the ramp
  of the level above (common with an arc lead, whose helical ramp of each
  level rides the same arc) and the ramp from the floor does not, the ramp
  starts on the floor and the band is fed straight down at the plunge
  feed, named (`entry: a ramp from the plunge height over the level above
  crosses an earlier ramp - fed straight down to the level above first`).

**Why.** The Prime Directive: a rapid that ends on the floor above with no
margin turns a small tool-length error, a chip or stock to leave into a
rapid into material (#6138, a real-machine report). The plunge entry
already stopped its rapid at the plunge height over the material top.

**Considered and dropped.**
- A rapid to the plunge height, then a straight feed down to the old ramp
  start on every level (no change of the ramp's shape): it breaks the pinned
  ramp-angle laws (every descending feed of a ramp entry within the angle,
  an axial move only as a named stand-in at the plunge feed), so it is kept
  only as the named crossing stand-in above.
- Adding the plunge height inside `descent::descent_from`: the pass-restart
  path passes a `from` that holds it already (it would be added twice), and
  `descent.rs` is at the 400-line limit.
- Applying `links.approach.feed_start` to ramps and helixes: #4720 keeps it
  a plunge-only setting.
- Changing the verifier's Crossing law to treat the band as air: a verifier
  law change, out of scope.

**Cost to change later.** Small: `lifted_from` and `push_lifted` in
`ladder_links.rs`, and three lines in `contour_wall_ramp.rs`. A lower
level's ramp or helix is longer by the plunge height, so a short lead or a
tight pocket can reach a named fallback where it did not before. The
path-kernel baselines `kernel_{bore,circular,contour,slot}_*.cl` moved with
this change. Pinned by
`crates/motion/tests/entry_links/level_entry_clearance.rs`.
