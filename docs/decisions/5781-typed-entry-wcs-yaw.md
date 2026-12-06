## #5781 - The typed pre-drilled entry point stays in Setup coordinates and enters the yawed planning frame at its one reader

**What was decided.** Under a pure WCS yaw the 2D Pocket is planned in the
turned frame `W_gen`. The typed pre-drilled entry point (#1449) is a world
(Setup `S`) point. It is carried into `W_gen` inside
`predrilled_typed::with_typed`, the one place that uses it as geometry
(the region check and the proved hole that the planner plunges down), with
the new `WcsYaw::enter_xy`. The stored parameters keep the point in `S`.

**Why.** Before the fix the planner read the `S` point as a `W_gen` point
and the path turned back on exit, so the plunge column moved (world X4 Y0
under yaw 90 plunged at X0 Y4, with no warning). Two other readers of the
point want `S`: the refusal and note texts, which must name the numbers
the user typed, and the "Do not touch" keep-out check (`clear_of_avoid`),
whose keep-out is built in `S` (`avoid.rs` turns it only for its own
`W_gen` users). Turning the point at its single geometric reader keeps all
three right.

**Dropped.** Turning the point in `wcs_yaw::rotate_params` with the other
picks (the review's temporary transform). It fixes the plunge, but then the
refusal texts print the turned numbers and the keep-out check compares a
`W_gen` point with an `S` keep-out. A comment in `rotate_params` says why
the typed point is not turned there.

**Pins.** `predrilled_entry` `typed::a_typed_point_keeps_its_world_place_under_a_wcs_yaw`
(origins (0,0), (5,-3), (2,1); yaw 90, 90, -30; first floor plunge at
world X4 Y0; the yaw-90 post has `G01 X4. Y0. Z-8. F200.` and not
`G01 X0. Y4. Z-8. F200.`) and
`typed::under_a_wcs_yaw_a_typed_point_outside_the_pocket_is_refused_with_its_own_numbers`
(a point that the old code took as inside the turned region). Both are red
without the fix.

**Cost to change later.** Small: one call site and one helper.
